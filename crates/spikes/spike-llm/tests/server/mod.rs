//! A local server that stands in for the provider, with invented streams and faults on request.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

/// What one request gets. Without one in the queue it gets the sound stream for its body.
#[derive(Debug, Clone)]
pub enum Reply {
    Sound,
    Status(u16),
    /// Sends the request on to this address, keeping the method and the body.
    Redirect(String),
    /// Never answers.
    Silent,
    /// The first text, then nothing, keeping the connection open.
    Stall,
    /// The first text, then keep-alive comments for ever.
    KeepAlive,
    /// The first text, then the connection closes before `[DONE]`.
    Cut,
    /// The whole stream with this as its text.
    Text(&'static str),
    /// The stream ends in order with this reason.
    Finish(&'static str),
}

#[derive(Default)]
struct Plan {
    queue: VecDeque<Reply>,
    /// Given to every request that the queue does not cover.
    otherwise: Option<Reply>,
    requests: Vec<(String, String)>,
    crlf: bool,
    cache_hits: u64,
}

pub struct Server {
    address: SocketAddr,
    plan: Arc<Mutex<Plan>>,
}

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("listens");
        let address = listener.local_addr().expect("an address");
        let plan = Arc::new(Mutex::new(Plan::default()));
        let shared = plan.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let plan = shared.clone();
                thread::spawn(move || answer(stream, &plan));
            }
        });
        Self { address, plan }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The reply to the request after those already scripted.
    pub fn then(&self, reply: Reply) -> &Self {
        self.plan.lock().expect("the plan").queue.push_back(reply);
        self
    }

    pub fn sound(&self, count: usize) -> &Self {
        (0..count).for_each(|_| {
            self.then(Reply::Sound);
        });
        self
    }

    pub fn always(&self, reply: Option<Reply>) {
        self.plan.lock().expect("the plan").otherwise = reply;
    }

    pub fn use_crlf(&self) {
        self.plan.lock().expect("the plan").crlf = true;
    }

    pub fn cache_hits(&self, tokens: u64) {
        self.plan.lock().expect("the plan").cache_hits = tokens;
    }

    /// The head and body of every request so far.
    pub fn requests(&self) -> Vec<(String, String)> {
        self.plan.lock().expect("the plan").requests.clone()
    }
}

fn chunk(delta: Value) -> String {
    let choice = json!({"index": 0, "delta": delta, "finish_reason": null});
    json!({"choices": [choice], "usage": null}).to_string()
}

fn events(body: &Value, reply: &Reply, hits: u64) -> (Vec<String>, Vec<String>) {
    let thinking = body["thinking"]["type"] == "enabled";
    let mut first = vec![chunk(json!({"role": "assistant", "content": ""}))];
    let mut rest = Vec::new();
    if thinking {
        first.push(chunk(json!({"reasoning_content": "pienso ¿cuál? "})));
    }
    let text = match reply {
        Reply::Text(text) => (*text).to_owned(),
        _ if body["response_format"]["type"] == "json_object" => {
            r#"{"answer": "Se aprieta a 25 N·m", "passages": [1]}"#.to_owned()
        }
        _ => "Se aprieta a 25 N·m, según el pasaje 1.".to_owned(),
    };
    let middle = text.chars().count().div_ceil(2);
    let head: String = text.chars().take(middle).collect();
    let tail: String = text.chars().skip(middle).collect();
    first.push(chunk(json!({"content": head})));
    rest.push(chunk(json!({"content": tail})));
    let reason = match reply {
        Reply::Finish(reason) => reason,
        _ => "stop",
    };
    let usage = json!({
        "prompt_tokens": 100, "completion_tokens": 40,
        "prompt_cache_hit_tokens": hits, "prompt_cache_miss_tokens": 100 - hits,
        "completion_tokens_details": {"reasoning_tokens": if thinking { 10 } else { 0 }},
    });
    let last = json!({"index": 0, "delta": {"content": ""}, "finish_reason": reason});
    rest.push(json!({"choices": [last], "usage": usage}).to_string());
    rest.push("[DONE]".to_owned());
    (first, rest)
}

/// Sends text in small pieces that cut characters in two.
fn send(stream: &mut TcpStream, text: &str) -> bool {
    text.as_bytes().chunks(7).all(|piece| {
        stream
            .write_all(piece)
            .and_then(|()| stream.flush())
            .is_ok()
    })
}

fn close(stream: &mut TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = std::io::copy(stream, &mut std::io::sink());
}

fn answer(mut stream: TcpStream, plan: &Mutex<Plan>) {
    let mut reader = BufReader::new(stream.try_clone().expect("clones"));
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head).unwrap_or(0) == 0 {
            return;
        }
    }
    let length = head
        .lines()
        .find_map(|line| {
            let line = line.to_ascii_lowercase();
            line.strip_prefix("content-length:")
                .and_then(|value| value.trim().parse().ok())
        })
        .unwrap_or(0);
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let body = String::from_utf8_lossy(&body).into_owned();
    let (reply, crlf, hits) = {
        let mut plan = plan.lock().expect("the plan");
        plan.requests.push((head, body.clone()));
        let reply = plan
            .queue
            .pop_front()
            .or_else(|| plan.otherwise.clone())
            .unwrap_or(Reply::Sound);
        (reply, plan.crlf, plan.cache_hits)
    };
    match reply {
        Reply::Silent => return thread::sleep(Duration::from_secs(60)),
        Reply::Status(code) => {
            let _ = write!(
                stream,
                "HTTP/1.1 {code} Invented\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
            return;
        }
        Reply::Redirect(to) => {
            let _ = write!(
                stream,
                "HTTP/1.1 307 Invented\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
            return;
        }
        _ => {}
    }
    let body: Value = serde_json::from_str(&body).expect("a JSON body");
    let (first, rest) = events(&body, &reply, hits);
    let end = if crlf { "\r\n" } else { "\n" };
    let framed = |events: Vec<String>| -> String {
        events
            .into_iter()
            .map(|data| format!(": keep-alive{end}{end}data: {data}{end}{end}"))
            .collect()
    };
    // No length: the stream ends when the connection closes.
    let header = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
    if !send(&mut stream, header) || !send(&mut stream, &format!("\u{feff}{}", framed(first))) {
        return;
    }
    match reply {
        // Ended in order: a socket that is only dropped may be seen as a broken connection.
        Reply::Cut => close(&mut stream),
        Reply::Stall => thread::sleep(Duration::from_secs(60)),
        Reply::KeepAlive => {
            while send(&mut stream, &format!(": keep-alive{end}{end}")) {
                thread::sleep(Duration::from_millis(50));
            }
        }
        _ => {
            send(&mut stream, &framed(rest));
            close(&mut stream);
        }
    }
}
