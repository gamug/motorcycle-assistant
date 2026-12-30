//! The long process: asks every planned unit that has no saved result, and can stop and resume.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ecta_core::{ApiKey, KeyName, KeyStore, Settings};
use ecta_dev_env::EnvKeyStore;
use ecta_progress::{Bars, Identity, Interrupt, Progress, Run, write_atomic};
use ecta_resilience::{Error, Policy, Resilient};
use reqwest::Client;
use reqwest::redirect;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Stop;
use crate::chat::{self, Answer, Call, Format, Question, Request, Unit, Usage};
use crate::ledger::{self, Ledger, MAX_CALLS, Refusal};

const PROVIDER: &str = "https://api.deepseek.com";
/// Attempts of one unit. They are all made by `ecta-resilience`: nothing else repeats a call.
const ATTEMPTS: u32 = 3;

pub struct Config {
    pub url: String,
    pub model: String,
    /// A file instead of the built-in questions.
    pub questions: Option<PathBuf>,
    pub data: PathBuf,
    pub repository: PathBuf,
    pub restart: bool,
    pub bars: Bars,
    pub idle_timeout: Duration,
    /// The limit of one unit, over all its attempts and the waits between them.
    pub total_timeout: Duration,
    pub retry_wait: Duration,
    pub progress_interval: Duration,
}

/// The environment source. A test server never gets the key of a `.env` file: only one that is
/// put in the environment for it.
pub fn key_store(
    url: &str,
    env_file: &Path,
    environment: impl Fn(&str) -> Option<OsString>,
) -> EnvKeyStore {
    if ledger::is_local(url) {
        let none = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-env-file-for-a-test-server");
        EnvKeyStore::load_from(&none, environment)
    } else {
        EnvKeyStore::load_from(env_file, environment)
    }
}

/// The key goes to the provider's own address or to this computer, nowhere else.
pub fn check_url(url: &str) -> Result<(), String> {
    if url == PROVIDER || ledger::is_local(url) {
        Ok(())
    } else {
        Err(format!(
            "the address must be {PROVIDER} or a server on this computer"
        ))
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    unit: String,
    thinking: bool,
    format: Format,
    outcome: String,
    finish_reason: Option<String>,
    content: Option<String>,
    reasoning_chars: Option<u64>,
    usage: Option<Usage>,
    /// At the peak price, from the usage.
    cost_nano_usd: Option<u64>,
    /// The SHA-256 of the rest, so that a damaged file is seen.
    digest: String,
}

impl Saved {
    fn new(unit: &Unit, answer: &Answer) -> Self {
        // A cancelled answer holds whatever had arrived, which differs from run to run.
        let whole = !answer.cancelled;
        let mut saved = Self {
            unit: unit.id.clone(),
            thinking: unit.thinking,
            format: unit.format,
            outcome: chat::outcome(unit.format, answer).to_owned(),
            finish_reason: answer.finish_reason.clone(),
            content: whole.then(|| answer.content.clone()),
            reasoning_chars: whole.then_some(answer.reasoning_chars),
            usage: answer.usage,
            cost_nano_usd: answer.usage.map(|usage| usage.cost()),
            digest: String::new(),
        };
        saved.digest = saved.expected_digest();
        saved
    }

    fn expected_digest(&self) -> String {
        let mut value = serde_json::to_value(self).unwrap_or_default();
        value["digest"] = "".into();
        hash(value.to_string().as_bytes())
    }

    /// The saved result of a unit, unless it is lost or damaged.
    fn read(folder: &Path, unit: &str) -> Option<Self> {
        let bytes = fs::read(result_file(folder, unit)).ok()?;
        let saved: Self = serde_json::from_slice(&bytes).ok()?;
        (saved.unit == unit && saved.digest == saved.expected_digest()).then_some(saved)
    }

    fn write(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder.join("units"))?;
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        write_atomic(&result_file(folder, &self.unit), &bytes)
    }
}

fn result_file(folder: &Path, unit: &str) -> PathBuf {
    folder.join(format!("units/{unit}.json"))
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn questions(file: Option<&Path>) -> Result<Vec<Question>, Stop> {
    let text = match file {
        Some(file) => fs::read_to_string(file)
            .map_err(|error| Stop::Failed(format!("reading the questions ({})", error.kind())))?,
        None => include_str!("questions.json").to_owned(),
    };
    let questions: Vec<Question> = serde_json::from_str(&text)
        .map_err(|_| Stop::Failed("the questions file is not valid".to_owned()))?;
    // An identifier names a file.
    let plain = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());
    let mut ids: Vec<&str> = questions
        .iter()
        .map(|question| question.id.as_str())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != questions.len() || !ids.iter().all(|id| plain(id)) {
        return Err(Stop::Failed(
            "each question needs its own identifier of letters and digits".to_owned(),
        ));
    }
    Ok(questions)
}

fn describe(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::Busy => "another run is using the ledger",
        Refusal::Damaged => "the ledger is damaged; it is never reset, so nothing is sent",
        Refusal::Calls => "ledger.calls: the limit of 30 calls is reached; no restart resets it",
        Refusal::Cost => "ledger.cost: the next call could pass the limit of 1 USD",
        Refusal::Write => "ledger.write: the ledger cannot be saved",
    }
}

fn has_results(data: &Path) -> bool {
    let entries = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
    entries(&data.join("runs")).any(|run| entries(&run.path().join("units")).next().is_some())
}

/// The ledger must be there once any result is: without it the count would start again.
fn open_ledger(config: &Config) -> Result<Ledger, Stop> {
    let path = ledger::path(&config.url, &config.data, &config.repository);
    if !path.exists() && has_results(&config.data) {
        return Err(Stop::Failed(
            "the ledger is missing although results are saved; put it back before going on"
                .to_owned(),
        ));
    }
    Ledger::open(&path).map_err(|refusal| Stop::Failed(describe(&refusal).to_owned()))
}

struct Asker<'a> {
    config: &'a Config,
    client: Client,
    key: ApiKey,
    calls: Resilient,
    ledger: RefCell<Ledger>,
}

impl Asker<'_> {
    /// One attempt: recorded at its worst cost, then sent, then settled at its real cost.
    async fn attempt(&self, unit: &Unit, body: &[u8]) -> Result<Answer, Call> {
        let worst = chat::worst_cost(body, unit.max_tokens());
        let entry = self
            .ledger
            .borrow_mut()
            .reserve(&unit.id, worst)
            .map_err(|refusal| Call::Refused(describe(&refusal)))?;
        let request = Request {
            url: &self.config.url,
            key: &self.key,
            body,
            idle: self.config.idle_timeout,
            cancel_at_first_text: unit.cancel,
        };
        let answer = chat::stream(&self.client, request).await;
        let real = match &answer {
            Ok(answer) => answer.usage.map(|usage| usage.cost()),
            Err(call) => call.is_free().then_some(0),
        };
        if let Some(real) = real
            && self.ledger.borrow_mut().settle(entry, real).is_err()
        {
            // The worst cost stays in the ledger, so the limit still holds.
            eprintln!("warning: the real cost of a call could not be saved");
        }
        answer
    }

    async fn ask(&self, unit: &Unit) -> Result<Answer, String> {
        let body = chat::body(&self.config.model, unit)
            .to_string()
            .into_bytes();
        self.calls
            .run("llm.chat", chat::classify, || self.attempt(unit, &body))
            .await
            .map_err(|error| match error {
                Error::Failed(call) => call.describe(),
                Error::TimedOut => Call::TimedOut.describe(),
                Error::Open => "llm.unavailable: too many failures in a row".to_owned(),
            })
    }
}

fn money(nano: u64) -> String {
    format!(
        "{}.{:06} USD",
        nano / 1_000_000_000,
        nano % 1_000_000_000 / 1000
    )
}

fn count(calls: usize, spent: u64) -> String {
    format!(
        "calls: {calls} of {MAX_CALLS}, cost at most {}",
        money(spent)
    )
}

fn summary(run: &Run, units: &[Unit]) -> String {
    let mut text = String::new();
    for unit in units {
        let Some(saved) = Saved::read(run.folder(), &unit.id) else {
            continue;
        };
        text += &format!("{} {}", unit.id, saved.outcome);
        for (name, value) in run.timings().get(&unit.id).into_iter().flatten() {
            text += &format!(" {name}={value}");
        }
        if let Some(usage) = saved.usage {
            text += &format!(
                " tokens_in={} cached={} tokens_out={} reasoning={} cost={}",
                usage.prompt_tokens,
                usage.cache_hit_tokens,
                usage.completion_tokens,
                usage.reasoning_tokens,
                money(usage.cost())
            );
        }
        text.push('\n');
    }
    text
}

fn timings(answer: &Answer) -> BTreeMap<String, u64> {
    [
        ("first_reasoning_ms", answer.first_reasoning_ms),
        ("first_text_ms", answer.first_text_ms),
        ("total_ms", Some(answer.total_ms)),
    ]
    .into_iter()
    .filter_map(|(name, value)| Some((name.to_owned(), value?)))
    .collect()
}

/// Runs, or continues, the planned calls. Returns what to print at the end.
pub async fn run(config: &Config, interrupt: &Interrupt) -> Result<String, Stop> {
    check_url(&config.url).map_err(Stop::Failed)?;
    let settings = Settings::from_map(&BTreeMap::from([
        ("LLM_URL".to_owned(), config.url.clone()),
        ("LLM_MODEL".to_owned(), config.model.clone()),
    ]))
    .map_err(|error| Stop::Failed(error.to_string()))?;
    let questions = questions(config.questions.as_deref())?;
    let units = chat::plan(&questions);
    let store = key_store(&config.url, &config.repository.join(".env"), |name| {
        std::env::var_os(name)
    });
    let key = store
        .get(KeyName::Llm)
        .await
        .map_err(|error| Stop::Failed(format!("reading the key: {error}")))?
        .ok_or_else(|| Stop::Failed("no key: set LLM_API_KEY in .env".to_owned()))?;
    let ledger = open_ledger(config)?;
    let canonical = serde_json::to_vec(&questions).unwrap_or_default();
    let identity = Identity {
        inputs: BTreeMap::from([("questions".to_owned(), hash(&canonical))]),
        versions: BTreeMap::from([("program".to_owned(), env!("CARGO_PKG_VERSION").to_owned())]),
        settings: BTreeMap::from([
            ("url".to_owned(), settings.llm_url().to_owned()),
            ("model".to_owned(), settings.llm_model().to_owned()),
            (
                "max_tokens".to_owned(),
                units
                    .iter()
                    .map(Unit::max_tokens)
                    .max()
                    .unwrap_or(0)
                    .to_string(),
            ),
        ]),
    };
    let mut run = Run::open(&config.data.join("runs"), identity, config.restart)
        .map_err(|error| Stop::Failed(format!("opening the saved progress: {error}")))?;
    if let Some(number) = run.restart_continued() {
        eprintln!("continuing run-{number:03}, which --restart began and did not finish");
    }
    let mut client = Client::builder()
        .user_agent("ecta-spike")
        .referer(false)
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10));
    if ledger::is_local(&config.url) {
        client = client.no_proxy();
    }
    let asker = Asker {
        config,
        client: client
            .build()
            .map_err(|_| Stop::Failed("preparing the connection (llm.client)".to_owned()))?,
        key,
        calls: Resilient::new(Policy {
            total_timeout: config.total_timeout,
            max_attempts: ATTEMPTS,
            first_wait: config.retry_wait,
            breaker_threshold: ATTEMPTS,
            breaker_open: config.total_timeout,
        }),
        ledger: RefCell::new(ledger),
    };
    let asked = ask_all(&asker, &mut run, &units, interrupt).await;
    let (calls, spent) = {
        let ledger = asker.ledger.borrow();
        (ledger.calls(), ledger.spent())
    };
    let counted = count(calls, spent);
    match asked {
        Ok(()) => Ok(format!("{}{counted}", summary(&run, &units))),
        Err(Stop::Failed(step)) => Err(Stop::Failed(format!("{}\n{counted}", run.stop(&step)))),
        Err(Stop::Interrupted(step)) => Err(Stop::Interrupted(run.stop(&step))),
    }
}

async fn ask_all(
    asker: &Asker<'_>,
    run: &mut Run,
    units: &[Unit],
    interrupt: &Interrupt,
) -> Result<(), Stop> {
    let state = |error: io::Error| Stop::Failed(format!("saving the state ({})", error.kind()));
    run.set_total(units.len() as u64).map_err(state)?;
    // The saved files decide what is done: a result that is lost or damaged is asked again, and
    // one that was saved just before a stop is not.
    for unit in units {
        let saved = Saved::read(run.folder(), &unit.id).is_some();
        if saved && !run.is_done(&unit.id) {
            run.finish(&unit.id, BTreeMap::new()).map_err(state)?;
        } else if !saved {
            run.redo(&unit.id).map_err(state)?;
        }
    }
    let config = asker.config;
    let progress = if config.bars == Bars::Off {
        Progress::plain(
            Some(units.len() as u64),
            run.done_count(),
            config.progress_interval,
            io::stderr(),
        )
    } else {
        Progress::stderr(config.bars, Some(units.len() as u64), run.done_count())
    };
    let mut asked = Ok(());
    for unit in units {
        if run.is_done(&unit.id) {
            continue;
        }
        asked = ask_one(asker, run, unit, &progress, interrupt).await;
        if asked.is_err() {
            break;
        }
    }
    progress.finish();
    asked?;
    run.complete().map_err(state)
}

async fn ask_one(
    asker: &Asker<'_>,
    run: &mut Run,
    unit: &Unit,
    progress: &Progress,
    interrupt: &Interrupt,
) -> Result<(), Stop> {
    let asking = format!("asking {}", unit.id);
    if interrupt.is_set() {
        return Err(Stop::Interrupted(asking));
    }
    let saving = |error: io::Error| Stop::Failed(format!("saving {} ({})", unit.id, error.kind()));
    run.start(&unit.id).map_err(saving)?;
    progress.begin(&unit.id);
    // The whole of it can be interrupted: the request, the stream and the waits before retries.
    let answer = tokio::select! {
        answer = asker.ask(unit) => {
            answer.map_err(|why| Stop::Failed(format!("{asking} ({why})")))?
        }
        () = interrupt.wait() => return Err(Stop::Interrupted(asking)),
    };
    Saved::new(unit, &answer)
        .write(run.folder())
        .map_err(saving)?;
    run.finish(&unit.id, timings(&answer)).map_err(saving)?;
    progress.advance();
    Ok(())
}

/// What the newest run has done and what the ledger has counted. It never says a run finished
/// when a result of it is lost or damaged.
pub fn status(config: &Config) -> String {
    let runs = config.data.join("runs");
    let mut text = ecta_progress::status(&runs);
    let newest = fs::read_dir(&runs)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("state.json").is_file())
        .max();
    if let Some(folder) = newest {
        let done: serde_json::Value = fs::read(folder.join("state.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let lost = done["done"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(unit, _)| Saved::read(&folder, unit).is_none())
            .count();
        if lost > 0 {
            text = text.replacen(
                ": finished",
                ": stopped before the end; run the same command again to resume",
                1,
            );
            text += &format!("\n{lost} result files are lost or damaged");
        }
    }
    let path = ledger::path(&config.url, &config.data, &config.repository);
    match ledger::totals(&path) {
        Some((calls, spent)) => format!("{}\n{}", text.trim_end(), count(calls, spent)),
        None => format!("{}\nthe ledger is damaged", text.trim_end()),
    }
}
