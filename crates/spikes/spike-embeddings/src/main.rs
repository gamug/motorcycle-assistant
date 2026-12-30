//! `spike-embeddings download` fetches the model or continues doing so; `spike-embeddings status`
//! shows how far that is; `spike-embeddings` embeds the invented passages offline.
//!
//! Options: `--data DIR`, `--model DIR`, `--manifest FILE`; for `download` also `--restart`,
//! `--bars`, `--no-bars`, `--idle-timeout-ms N`, `--retry-wait-ms N`, `--progress-interval-ms N`
//! and `--stop-after-bytes N` (interrupts after N bytes, for the tests); for the run `--threads N`.

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ecta_progress::{Interrupt, status, take_bars_flag};
use spike_embeddings::Stop;
use spike_embeddings::download::{self, download};
use spike_embeddings::embed;
use spike_embeddings::manifest::Manifest;
use tracing_subscriber::filter::LevelFilter;

/// Threads of one embedding, fixed so that a run does not depend on the machine's count.
const THREADS: u64 = 8;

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

    fn path(&mut self, name: &str, default: PathBuf) -> Result<PathBuf, Stop> {
        Ok(self.take(name)?.map_or(default, PathBuf::from))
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

    /// The argument is not repeated: it may be a path.
    fn done(&self) -> Result<(), Stop> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Stop::Failed("unknown argument".to_owned()))
        }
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let data = options.path("--data", root.join("data/spike-embeddings"))?;
    let state = data.join("download");
    let model =
        |options: &mut Options| options.path("--model", root.join("vendor/multilingual-e5-small"));
    let manifest = |options: &mut Options| match options.take("--manifest")? {
        Some(path) => Manifest::read(Path::new(&path)).map_err(Stop::Failed),
        None => Ok(Manifest::pinned()),
    };
    match command.as_str() {
        "status" => {
            options.done()?;
            Ok(status(&state))
        }
        "download" => {
            let config = download::Config {
                manifest: manifest(&mut options)?,
                model: model(&mut options)?,
                state,
                idle_timeout: options.millis("--idle-timeout-ms", 30_000)?,
                retry_wait: options.millis("--retry-wait-ms", 1_000)?,
                restart: options.flag("--restart"),
                bars,
                progress_interval: options.millis("--progress-interval-ms", 5_000)?,
                stop_after_bytes: options.number("--stop-after-bytes")?,
            };
            options.done()?;
            let interrupt = Interrupt::listen();
            download(&config, &interrupt).await
        }
        "run" => {
            let threads = options.number("--threads")?.unwrap_or(THREADS);
            let config = embed::Config {
                manifest: manifest(&mut options)?,
                model: model(&mut options)?,
                data,
                threads: usize::try_from(threads).unwrap_or(usize::MAX),
            };
            options.done()?;
            embed::run(&config)
        }
        _ => Err(Stop::Failed(
            "the commands are run, download and status".to_owned(),
        )),
    }
}

// Two threads, so that an interruption is seen while a file is hashed.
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
