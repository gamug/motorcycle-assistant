//! `spike-llm` asks the planned invented questions, or continues doing so; `spike-llm status`
//! shows how far that is and what it has cost.
//!
//! Options: `--data DIR`, `--url URL` (the provider or a test server on this computer), `--model
//! NAME`, `--questions FILE`, `--restart`, `--bars`, `--no-bars`, `--idle-timeout-ms N`,
//! `--total-timeout-ms N`, `--retry-wait-ms N`, `--progress-interval-ms N` and
//! `--interrupt-after-ms N` (interrupts after that long, for the tests). The ledger of calls to
//! the provider is always `data/spike-llm/ledger.json` in the repository, whatever `--data` says.

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ecta_core::Settings;
use ecta_progress::{Interrupt, take_bars_flag};
use spike_llm::Stop;
use spike_llm::run::{self, Config};
use tracing_subscriber::filter::LevelFilter;

/// The options left after the command, each with its value.
struct Options(Vec<String>);

impl Options {
    /// The value of an option. Given more than once, the last one wins.
    fn take(&mut self, name: &str) -> Result<Option<String>, Stop> {
        let mut value = None;
        while let Some(at) = self.0.iter().position(|arg| arg == name) {
            if at + 1 >= self.0.len() {
                return Err(Stop::Failed(format!("{name} needs a value")));
            }
            self.0.remove(at);
            value = Some(self.0.remove(at));
        }
        Ok(value)
    }

    fn number(&mut self, name: &str) -> Result<Option<u64>, Stop> {
        self.take(name)?
            .map(|value| match value.parse() {
                Ok(number) if number > 0 => Ok(number),
                _ => Err(Stop::Failed(format!("{name} needs a number above zero"))),
            })
            .transpose()
    }

    fn millis(&mut self, name: &str, default: u64) -> Result<Duration, Stop> {
        Ok(Duration::from_millis(self.number(name)?.unwrap_or(default)))
    }

    fn flag(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|arg| arg != name);
        self.0.len() < before
    }
}

async fn command() -> Result<String, Stop> {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let bars = take_bars_flag(&mut args);
    let command = match args.first().map(String::as_str) {
        Some(first) if !first.starts_with('-') => args.remove(0),
        _ => "run".to_owned(),
    };
    let mut options = Options(args);
    // The repository root, so that a run does not depend on the working folder.
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let defaults = Settings::default();
    let config = Config {
        url: options
            .take("--url")?
            .unwrap_or_else(|| defaults.llm_url().to_owned()),
        model: options
            .take("--model")?
            .unwrap_or_else(|| defaults.llm_model().to_owned()),
        questions: options.take("--questions")?.map(PathBuf::from),
        data: options
            .take("--data")?
            .map_or_else(|| repository.join("data/spike-llm"), PathBuf::from),
        restart: options.flag("--restart"),
        bars,
        idle_timeout: options.millis("--idle-timeout-ms", 60_000)?,
        total_timeout: options.millis("--total-timeout-ms", 300_000)?,
        retry_wait: options.millis("--retry-wait-ms", 1_000)?,
        progress_interval: options.millis("--progress-interval-ms", 5_000)?,
        repository,
    };
    // Zero interrupts before anything starts.
    let interrupt_after = options
        .take("--interrupt-after-ms")?
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| Stop::Failed("--interrupt-after-ms needs a number".to_owned()))
        })
        .transpose()?;
    // The argument is not repeated: it may be a path.
    if !options.0.is_empty() {
        return Err(Stop::Failed("unknown argument".to_owned()));
    }
    match command.as_str() {
        "status" => Ok(run::status(&config)),
        "run" => {
            let interrupt = Interrupt::listen();
            if interrupt_after == Some(0) {
                interrupt.trigger();
            } else if let Some(after) = interrupt_after {
                let interrupt = interrupt.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(after)).await;
                    interrupt.trigger();
                });
            }
            run::run(&config, &interrupt).await
        }
        _ => Err(Stop::Failed("the commands are run and status".to_owned())),
    }
}

// Two threads, so that an interruption is seen while a file is written.
#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(LevelFilter::WARN)
        .with_ansi(false)
        .init();
    match command().await {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(Stop::Failed(message)) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
        Err(Stop::Interrupted(message)) => {
            eprintln!("interrupted: {message}");
            ExitCode::from(130)
        }
    }
}
