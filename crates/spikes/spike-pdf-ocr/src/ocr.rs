//! `tesseract.exe` as a child process, through `ecta-resilience`. The image goes in through its
//! standard input, so no picture of a page is written to disk. Its error output is discarded,
//! because it may carry text or paths, and errors are only stable codes.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ecta_resilience::{Error, Failure, Policy, Resilient, Verdict};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

/// The most text one page may give.
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;
/// A word below this confidence is counted as doubtful.
pub const LOW_CONFIDENCE: f64 = 60.0;
/// Tesseract's own threads: one, so that one page takes one core.
pub const THREADS: &str = "1";
pub const PAGE_SEGMENTATION: &str = "3";

#[derive(Debug, PartialEq)]
pub struct OcrText {
    pub text: String,
    pub words: u32,
    pub mean_confidence: Option<f64>,
    pub low_words: u32,
}

/// Rebuilds the lines from the words of Tesseract's TSV output.
pub fn parse_tsv(tsv: &str) -> OcrText {
    let mut text = String::new();
    let mut line = None;
    let (mut words, mut low_words, mut sum) = (0_u32, 0_u32, 0.0_f64);
    for row in tsv.lines() {
        let fields: Vec<&str> = row.split('\t').collect();
        // Level 5 is a word.
        let [
            "5",
            page,
            block,
            paragraph,
            number,
            _,
            _,
            _,
            _,
            _,
            confidence,
            word,
        ] = fields[..]
        else {
            continue;
        };
        let Ok(confidence) = confidence.parse::<f64>() else {
            continue;
        };
        if confidence < 0.0 || word.trim().is_empty() {
            continue;
        }
        let here = (page, block, paragraph, number);
        if let Some(previous) = line {
            text.push(if previous == here { ' ' } else { '\n' });
        }
        line = Some(here);
        text.push_str(word);
        words += 1;
        low_words += u32::from(confidence < LOW_CONFIDENCE);
        sum += confidence;
    }
    OcrText {
        text,
        words,
        mean_confidence: (words > 0).then(|| crate::measure::round2(sum / f64::from(words))),
        low_words,
    }
}

#[derive(Debug, Clone, Copy)]
enum Fault {
    NotStarted,
    /// It ran and refused the page.
    Refused,
    /// It ended without an exit code of its own, which another attempt may survive.
    Crashed,
    Pipe,
    /// It wrote more than one page can hold.
    TooMuch,
}

impl Fault {
    fn code(self) -> &'static str {
        match self {
            Self::NotStarted => "ocr.not_started",
            Self::Refused => "ocr.refused",
            Self::Crashed => "ocr.crashed",
            Self::Pipe => "ocr.pipe",
            Self::TooMuch => "ocr.too_much_output",
        }
    }

    fn verdict(&self) -> Verdict {
        let failure = match self {
            Self::NotStarted => Failure::Unavailable,
            Self::Refused | Self::TooMuch => Failure::Refused,
            Self::Crashed | Self::Pipe => Failure::Busy,
        };
        Verdict {
            failure,
            code: self.code(),
            result_code: None,
        }
    }
}

pub struct Tesseract {
    exe: PathBuf,
    resilient: Resilient,
}

impl Tesseract {
    pub fn new(exe: PathBuf, timeout: Duration) -> Self {
        Self {
            exe,
            resilient: Resilient::new(Policy {
                total_timeout: timeout,
                max_attempts: 2,
                first_wait: Duration::from_millis(200),
                breaker_threshold: 3,
                breaker_open: Duration::from_secs(30),
            }),
        }
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    async fn call(&self, args: &[&str], input: &[u8]) -> Result<String, &'static str> {
        let attempt = || run(&self.exe, args, input, MAX_OUTPUT);
        self.resilient
            .run("ocr.tesseract", Fault::verdict, attempt)
            .await
            .map_err(|error| match error {
                Error::Open => "ocr.breaker_open",
                Error::TimedOut => "ocr.timed_out",
                Error::Failed(fault) => fault.code(),
            })
    }

    /// The first line of `tesseract --version`.
    pub async fn version(&self) -> Result<String, &'static str> {
        let output = self.call(&["--version"], &[]).await?;
        Ok(output.lines().next().unwrap_or_default().trim().to_owned())
    }

    /// Reads a PGM or PNG image made at `dpi` dots per inch, in the named languages.
    pub async fn read(
        &self,
        image: &[u8],
        dpi: u32,
        languages: &str,
    ) -> Result<OcrText, &'static str> {
        let dpi = dpi.to_string();
        let args = [
            "stdin",
            "stdout",
            "-l",
            languages,
            "--psm",
            PAGE_SEGMENTATION,
            "--dpi",
            &dpi,
            // Asks for TSV without a configuration file of the installation.
            "-c",
            "tessedit_create_tsv=1",
        ];
        Ok(parse_tsv(&self.call(&args, image).await?))
    }
}

async fn run(exe: &Path, args: &[&str], input: &[u8], most: u64) -> Result<String, Fault> {
    let mut child = Command::new(exe)
        .args(args)
        .env("OMP_THREAD_LIMIT", THREADS)
        // The language data is the one beside the program, whose hashes are recorded.
        .env_remove("TESSDATA_PREFIX")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // A call given up, by its time limit or an interruption, leaves no process behind.
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Fault::NotStarted)?;
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(Fault::Pipe);
    };
    let write = async move {
        // A program that ends without reading its input is judged by its exit status.
        let _ = stdin.write_all(input).await;
    };
    let mut output = Vec::new();
    let drain = async {
        let mut stdout = stdout;
        (&mut stdout).take(most).read_to_end(&mut output).await?;
        // The rest is read and thrown away, so that the program can end.
        tokio::io::copy(&mut stdout, &mut tokio::io::sink()).await
    };
    let (_, beyond) = tokio::join!(write, drain);
    let beyond = beyond.map_err(|_| Fault::Pipe)?;
    let status = child.wait().await.map_err(|_| Fault::Pipe)?;
    match status.code() {
        Some(0) if beyond > 0 => Err(Fault::TooMuch),
        Some(0) => String::from_utf8(output).map_err(|_| Fault::Refused),
        Some(1) => Err(Fault::Refused),
        _ => Err(Fault::Crashed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call given up, as by its time limit, kills the program it started.
    #[tokio::test]
    async fn a_call_given_up_leaves_no_program_running() {
        // A space in the name, so that the quotes in the script are needed.
        let folder = std::env::temp_dir().join(format!("spike kill {}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("creates");
        let marker = folder.join("still-running");
        let script = folder.join("script.cmd");
        // Writes the marker beside itself about three seconds after it starts.
        std::fs::write(
            &script,
            "@ping -n 4 127.0.0.1 >nul\r\n@echo x>\"%~dp0still-running\"\r\n",
        )
        .expect("writes");
        let args = ["/c", script.to_str().expect("a UTF-8 path")];
        let cmd = Path::new("cmd.exe");
        // Left to end, it writes the marker: without this, the check below proves nothing.
        assert!(run(cmd, &args, &[], 1024).await.is_ok(), "the script fails");
        let appears = marker.exists();
        if appears {
            std::fs::remove_file(&marker).expect("removes");
        }
        let call = run(cmd, &args, &[], 1024);
        let given_up = tokio::time::timeout(Duration::from_millis(500), call).await;
        tokio::time::sleep(Duration::from_secs(6)).await;
        let written = marker.exists();
        std::fs::remove_dir_all(&folder).expect("removes");
        assert!(appears, "the script never writes its marker");
        assert!(given_up.is_err(), "it ended before it was given up");
        assert!(!written, "the program went on");
    }

    /// A program that writes far more than the limit, and more than a pipe holds.
    #[tokio::test]
    async fn too_much_output_is_refused_and_not_left_to_the_time_limit() {
        let folder = std::env::temp_dir().join(format!("spike-ocr-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("creates");
        let file = folder.join("chatty.txt");
        std::fs::write(&file, vec![b'a'; 4 * 1024 * 1024]).expect("writes");
        let path = file.to_str().expect("a UTF-8 path");
        let cmd = Path::new("cmd.exe");
        let limit = Duration::from_secs(20);
        let args = ["/c", "type", path];
        let call = run(cmd, &args, &[], 1024);
        let result = tokio::time::timeout(limit, call).await;
        std::fs::remove_dir_all(&folder).expect("removes");
        let fault = result.expect("it ended by itself").map(|out| out.len());
        assert_eq!(fault.map_err(Fault::code), Err("ocr.too_much_output"));
    }
}
