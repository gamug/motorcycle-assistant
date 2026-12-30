//! `spike-pdf-ocr` runs or resumes the spike; `spike-pdf-ocr status` shows how far it is;
//! `spike-pdf-ocr invented --out FILE` writes the invented PDF.
//!
//! Options: `--restart`, `--bars`, `--no-bars`, `--input DIR`, `--data DIR`, `--pdfium FILE`,
//! `--tesseract FILE` (or `TESSERACT_PATH`), `--pages N`, `--dpi N`, `--invented-dpis N,N`,
//! `--ocr-timeout SECONDS`, `--stop-after N` (interrupts after N pages, for the tests).

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use ecta_progress::{Interrupt, status, take_bars_flag, write_atomic};
use spike_pdf_ocr::invented;
use spike_pdf_ocr::pipeline::{Config, Stop, bind, run};
use tracing_subscriber::filter::LevelFilter;

/// The options left after the command, each with its value.
struct Options(Vec<String>);

impl Options {
    /// The value of an option. Given more than once, the last one wins.
    fn take(&mut self, name: &str) -> Result<Option<String>, String> {
        let mut value = None;
        while let Some(at) = self.0.iter().position(|arg| arg == name) {
            if at + 1 >= self.0.len() {
                return Err(format!("{name} needs a value"));
            }
            self.0.remove(at);
            value = Some(self.0.remove(at));
        }
        Ok(value)
    }

    fn path(&mut self, name: &str, default: PathBuf) -> Result<PathBuf, String> {
        Ok(self.take(name)?.map_or(default, PathBuf::from))
    }

    fn number(&mut self, name: &str, default: u32) -> Result<u32, String> {
        match self.take(name)? {
            None => Ok(default),
            Some(value) => positive(name, &value),
        }
    }

    fn flag(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|arg| arg != name);
        self.0.len() < before
    }

    /// The argument is not repeated: it may be a path.
    fn done(&self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("unknown argument".to_owned())
        }
    }
}

fn positive(name: &str, value: &str) -> Result<u32, String> {
    match value.parse() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!("{name} needs a number above zero")),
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
    let usage = Stop::Failed;
    // The repository root, so that a run does not depend on the working folder.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let data = options
        .path("--data", root.join("data/spike-pdf-ocr"))
        .map_err(usage)?;
    let pdfium = options
        .path("--pdfium", root.join("vendor/pdfium/pdfium.dll"))
        .map_err(usage)?;
    match command.as_str() {
        "status" => {
            options.done().map_err(usage)?;
            Ok(status(&data))
        }
        "invented" => {
            let out = options.take("--out").map_err(usage)?;
            options.done().map_err(usage)?;
            let out = out.ok_or_else(|| usage("--out is required".to_owned()))?;
            let pdfium = bind(&pdfium).map_err(|code| usage(code.to_owned()))?;
            let made = invented::generate(&pdfium).map_err(|code| usage(code.to_owned()))?;
            write_atomic(Path::new(&out), &made.pdf)
                .map_err(|e| usage(format!("writing the PDF ({})", e.kind())))?;
            Ok(format!("{} invented pages written", made.pages.len()))
        }
        "run" => {
            let default_tesseract = env::var_os("TESSERACT_PATH")
                .filter(|path| !path.is_empty())
                .map_or_else(
                    || PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
                    PathBuf::from,
                );
            let invented_dpis = options
                .take("--invented-dpis")
                .map_err(usage)?
                .unwrap_or_else(|| "150,200,300,400".to_owned())
                .split(',')
                .map(|value| positive("--invented-dpis", value))
                .collect::<Result<Vec<_>, _>>()
                .map_err(usage)?;
            let stop_after = options.take("--stop-after").map_err(usage)?;
            let config = Config {
                input: options.path("--input", root.join("input")).map_err(usage)?,
                tesseract: options
                    .path("--tesseract", default_tesseract)
                    .map_err(usage)?,
                pages: options.number("--pages", 20).map_err(usage)?,
                dpi: options.number("--dpi", 200).map_err(usage)?,
                invented_dpis,
                ocr_timeout: Duration::from_secs(
                    options.number("--ocr-timeout", 120).map_err(usage)?.into(),
                ),
                restart: options.flag("--restart"),
                stop_after: stop_after
                    .map(|value| positive("--stop-after", &value).map(u64::from))
                    .transpose()
                    .map_err(usage)?,
                bars,
                data,
                pdfium,
            };
            options.done().map_err(usage)?;
            let interrupt = Interrupt::listen();
            run(&config, &interrupt).await
        }
        _ => Err(usage(
            "the commands are run, status and invented".to_owned(),
        )),
    }
}

// Two threads, so that an interruption is seen while PDFium works.
#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> ExitCode {
    // A panic message could repeat text of a page or a file name: only its place is shown.
    std::panic::set_hook(Box::new(|info| {
        let place = info
            .location()
            .map(|at| format!("{}:{}", at.file(), at.line()))
            .unwrap_or_default();
        eprintln!("internal error at {place}; run the same command again to resume");
    }));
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
