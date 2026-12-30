//! The planned calls, what each one sends, and reading one streamed answer.

use std::time::{Duration, Instant};

use ecta_core::ApiKey;
use ecta_resilience::{Failure, Verdict};
use reqwest::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::sse::Parser;

/// The most tokens one answer may take. With thinking, its reasoning counts too.
const MAX_TOKENS: u32 = 800;
const MAX_TOKENS_THINKING: u32 = 4000;

// Prices of `deepseek-flash` in billionths of a dollar a token, the peak rates of
// https://api-docs.deepseek.com/quick_start/pricing read on 2026-12-30. Off-peak hours cost
// half, so a cost worked out with these is never too low.
const HIT_PRICE: u64 = 6;
const MISS_PRICE: u64 = 300;
const OUTPUT_PRICE: u64 = 1200;

/// The fixed parts of a request.
#[derive(Debug, Clone, Copy)]
pub struct Templates {
    pub system: &'static str,
    /// Added to the system prompt of a JSON answer.
    pub json: &'static str,
    pub max_tokens: u32,
    pub max_tokens_thinking: u32,
}

pub const TEMPLATES: Templates = Templates {
    system: "You help a motorcycle mechanic. Answer briefly, only from the numbered passages, in \
             the language of the question.",
    json: " Reply with one json object and nothing else, such as \
           {\"answer\": \"text\", \"passages\": [1]}.",
    max_tokens: MAX_TOKENS,
    max_tokens_thinking: MAX_TOKENS_THINKING,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Question {
    pub id: String,
    pub question: String,
    pub passages: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Text,
    Json,
}

/// One planned call: with its retries, one unit of work.
#[derive(Debug, Clone)]
pub struct Unit {
    pub id: String,
    pub thinking: bool,
    pub format: Format,
    /// The answer is dropped at its first text.
    pub cancel: bool,
    pub question: Question,
}

impl Unit {
    fn new(question: &Question, kind: &str, thinking: bool, repeat: &str) -> Self {
        let on = if thinking { "on" } else { "off" };
        Self {
            id: format!("{}-{kind}-{on}{repeat}", question.id),
            thinking,
            format: if kind == "json" {
                Format::Json
            } else {
                Format::Text
            },
            cancel: kind == "cancel",
            question: question.clone(),
        }
    }

    pub fn max_tokens(&self, templates: &Templates) -> u32 {
        if self.thinking {
            templates.max_tokens_thinking
        } else {
            templates.max_tokens
        }
    }
}

/// Text answers twice with thinking off and on, in turns so that a slow moment of the service
/// touches both; then one JSON answer of each; then one cancelled answer.
pub fn plan(questions: &[Question]) -> Vec<Unit> {
    let mut units = Vec::new();
    for repeat in ["-1", "-2"] {
        for question in questions {
            units.extend([false, true].map(|on| Unit::new(question, "text", on, repeat)));
        }
    }
    for question in questions {
        units.extend([false, true].map(|on| Unit::new(question, "json", on, "")));
    }
    units.extend(
        questions
            .first()
            .map(|question| Unit::new(question, "cancel", false, "")),
    );
    units
}

/// The request body. It names no user.
pub fn body(model: &str, unit: &Unit, templates: &Templates) -> Value {
    let mut system = templates.system.to_owned();
    if unit.format == Format::Json {
        system.push_str(templates.json);
    }
    let mut user = String::new();
    for (number, passage) in unit.question.passages.iter().enumerate() {
        user.push_str(&format!("[{}] {passage}\n", number + 1));
    }
    user.push_str(&format!("\n{}", unit.question.question));
    let thinking = if unit.thinking { "enabled" } else { "disabled" };
    let mut body = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "stream": true,
        "stream_options": {"include_usage": true},
        "max_tokens": unit.max_tokens(templates),
        "thinking": {"type": thinking},
    });
    if unit.format == Format::Json {
        body["response_format"] = json!({"type": "json_object"});
    }
    body
}

/// The requests of an invented question with every fixed part in them, so that a change to a
/// prompt or to the shape of a request can be told.
pub fn template_requests(templates: &Templates) -> String {
    let question = Question {
        id: "q".to_owned(),
        question: "question".to_owned(),
        passages: vec!["passage".to_owned()],
    };
    [("text", false), ("json", true)]
        .map(|(kind, thinking)| {
            body("", &Unit::new(&question, kind, thinking, ""), templates).to_string()
        })
        .join("\n")
}

/// The most one attempt can cost: a token is at least one byte of the request, with room for what
/// the provider adds around the messages, and no more tokens than `max_tokens` come back.
pub fn worst_cost(body: &[u8], max_tokens: u32) -> u64 {
    (body.len() as u64 + 512) * MISS_PRICE + u64::from(max_tokens) * OUTPUT_PRICE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub reasoning_tokens: u64,
    pub cache_hit_tokens: u64,
    pub cache_miss_tokens: u64,
}

impl Usage {
    fn read(usage: &Value) -> Option<Self> {
        let prompt = usage["prompt_tokens"].as_u64()?;
        let hit = usage["prompt_cache_hit_tokens"].as_u64().unwrap_or(0);
        Some(Self {
            prompt_tokens: prompt,
            completion_tokens: usage["completion_tokens"].as_u64()?,
            reasoning_tokens: usage["completion_tokens_details"]["reasoning_tokens"]
                .as_u64()
                .unwrap_or(0),
            cache_hit_tokens: hit,
            cache_miss_tokens: usage["prompt_cache_miss_tokens"]
                .as_u64()
                .unwrap_or_else(|| prompt.saturating_sub(hit)),
        })
    }

    pub fn cost(&self) -> u64 {
        self.cache_hit_tokens * HIT_PRICE
            + self.cache_miss_tokens * MISS_PRICE
            + self.completion_tokens * OUTPUT_PRICE
    }
}

/// Why an attempt gave no answer. None of it holds text of an error or of the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// No connection could be made, so nothing was sent.
    Offline,
    Status(u16),
    TimedOut,
    Stream(&'static str),
    /// The ledger refused: nothing was sent.
    Refused(&'static str),
}

impl Call {
    /// Whether nothing can have been billed: nothing was sent, or the request was turned down.
    pub fn is_free(self) -> bool {
        match self {
            Self::Offline | Self::Refused(_) => true,
            Self::Status(status) => (400..500).contains(&status),
            Self::TimedOut | Self::Stream(_) => false,
        }
    }

    pub fn describe(self) -> String {
        match self {
            Self::Offline => {
                "llm.offline: no connection to the provider; is there internet?".into()
            }
            Self::Status(401) => {
                "llm.key_rejected: the provider rejected the key (HTTP 401)".into()
            }
            Self::Status(402) => "llm.no_balance: the account has no balance (HTTP 402)".into(),
            Self::Status(429) => "llm.rate_limited: too many requests (HTTP 429)".into(),
            Self::Status(status @ 500..) => {
                format!("llm.server: the provider failed (HTTP {status})")
            }
            Self::Status(status) => format!("llm.http.{status}: the request was refused"),
            Self::TimedOut => "llm.timed_out: no answer in time".into(),
            Self::Stream(why) => format!("llm.stream.{why}"),
            Self::Refused(why) => why.to_owned(),
        }
    }
}

/// Only a refusal is final: the rest may pass, and `ecta-resilience` bounds the attempts.
pub fn classify(call: &Call) -> Verdict {
    let (failure, code, result_code) = match *call {
        Call::Offline => (Failure::Busy, "llm.offline", None),
        Call::Status(status) if status == 429 || status >= 500 => {
            (Failure::Busy, "llm.http", Some(u32::from(status)))
        }
        Call::Status(status) => (Failure::Refused, "llm.http", Some(u32::from(status))),
        Call::TimedOut => (Failure::Busy, "llm.timed_out", None),
        Call::Stream(_) => (Failure::Busy, "llm.stream", None),
        Call::Refused(_) => (Failure::Refused, "llm.ledger", None),
    };
    Verdict {
        failure,
        code,
        result_code,
    }
}

#[derive(Debug, Default)]
pub struct Answer {
    pub content: String,
    pub reasoning_chars: u64,
    pub finish_reason: Option<String>,
    pub usage: Option<Usage>,
    pub cancelled: bool,
    pub first_reasoning_ms: Option<u64>,
    pub first_text_ms: Option<u64>,
    pub total_ms: u64,
}

pub struct Request<'a> {
    pub url: &'a str,
    pub key: &'a ApiKey,
    pub body: &'a [u8],
    /// The longest time without the answer or new bytes. Keep-alive comments are bytes.
    pub idle: Duration,
    pub cancel_at_first_text: bool,
}

fn millis(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// One attempt: sends the request and reads its stream to `[DONE]`. Dropping it, or returning at
/// the first text, closes the connection, which is how a request is cancelled.
pub async fn stream(client: &Client, request: Request<'_>) -> Result<Answer, Call> {
    let mut authorization = HeaderValue::from_str(&format!("Bearer {}", request.key.expose()))
        .map_err(|_| Call::Refused("llm.key: the key cannot be sent in a header"))?;
    authorization.set_sensitive(true);
    let started = Instant::now();
    let send = client
        .post(format!("{}/chat/completions", request.url))
        .header(AUTHORIZATION, authorization)
        .header(CONTENT_TYPE, "application/json")
        .body(request.body.to_vec())
        .send();
    let mut response = match timeout(request.idle, send).await {
        Err(_) => return Err(Call::TimedOut),
        Ok(Err(error)) if error.is_connect() => return Err(Call::Offline),
        Ok(Err(_)) => return Err(Call::Stream("request")),
        Ok(Ok(response)) => response,
    };
    if !response.status().is_success() {
        return Err(Call::Status(response.status().as_u16()));
    }
    let mut parser = Parser::default();
    let mut answer = Answer::default();
    loop {
        let chunk = match timeout(request.idle, response.chunk()).await {
            Err(_) => return Err(Call::TimedOut),
            Ok(Err(_)) => return Err(Call::Stream("broken")),
            Ok(Ok(None)) => return Err(Call::Stream("stopped_early")),
            Ok(Ok(Some(chunk))) => chunk,
        };
        for data in parser.push(&chunk).map_err(|_| Call::Stream("not_text"))? {
            if data == "[DONE]" {
                answer.total_ms = millis(started);
                return match answer.finish_reason.as_deref() {
                    Some("insufficient_system_resource" | "aborted") => {
                        Err(Call::Stream("cut_by_provider"))
                    }
                    Some(_) => Ok(answer),
                    None => Err(Call::Stream("stopped_early")),
                };
            }
            let event: Value = serde_json::from_str(&data).map_err(|_| Call::Stream("not_json"))?;
            if !event["error"].is_null() {
                return Err(Call::Stream("error"));
            }
            answer.usage = Usage::read(&event["usage"]).or(answer.usage);
            let choice = &event["choices"][0];
            if let Some(reason) = choice["finish_reason"].as_str() {
                answer.finish_reason = Some(reason.to_owned());
            }
            if let Some(text) = choice["delta"]["reasoning_content"].as_str()
                && !text.is_empty()
            {
                answer.first_reasoning_ms.get_or_insert(millis(started));
                answer.reasoning_chars += text.chars().count() as u64;
            }
            if let Some(text) = choice["delta"]["content"].as_str()
                && !text.is_empty()
            {
                answer.first_text_ms.get_or_insert(millis(started));
                answer.content.push_str(text);
                if request.cancel_at_first_text {
                    answer.cancelled = true;
                    answer.total_ms = millis(started);
                    return Ok(answer);
                }
            }
        }
    }
}

/// What kind of result an answer is. A blank or broken one is a result like any other.
pub fn outcome(format: Format, answer: &Answer) -> &'static str {
    let reason = answer.finish_reason.as_deref();
    let cut = reason == Some("length");
    if answer.cancelled {
        return "cancelled";
    }
    if reason == Some("content_filter") {
        return "filtered";
    }
    if answer.content.trim().is_empty() {
        return if cut { "cut_off" } else { "blank" };
    }
    match format {
        Format::Text if cut => "cut_off",
        Format::Text => "answered",
        Format::Json => match serde_json::from_str::<Value>(&answer.content) {
            Ok(value) if value["answer"].is_string() && value["passages"].is_array() => {
                "valid_json"
            }
            Ok(_) => "wrong_shape",
            Err(_) if cut => "cut_off",
            Err(_) => "invalid_json",
        },
    }
}
