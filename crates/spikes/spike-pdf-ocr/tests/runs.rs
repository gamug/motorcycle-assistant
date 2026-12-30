//! The long-process rules, on the program itself. The input folder holds only copies of the
//! invented PDF, never a manual.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::{TempDir, tempdir};

/// A file name that must appear in nothing the program writes.
const NAME: &str = "nombre-secreto";

struct Fixture {
    folder: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let folder = tempdir().expect("a folder");
        let input = folder.path().join("input");
        fs::create_dir(&input).expect("creates");
        // Stand-ins for manuals: the invented PDF, which `invented` writes out.
        let made = folder.path().join("made.pdf");
        succeed(
            command(folder.path())
                .args(["invented", "--out"])
                .arg(&made),
        );
        fs::copy(&made, input.join(format!("{NAME}.pdf"))).expect("copies");
        let mut other = fs::read(&made).expect("reads");
        other.extend_from_slice(b"\n% another copy\n");
        fs::write(input.join(format!("{NAME}-2.PDF")), other).expect("writes");
        fs::write(input.join(format!("{NAME}.txt")), "not a manual").expect("writes");
        Self { folder }
    }

    fn input(&self) -> PathBuf {
        self.folder.path().join("input")
    }

    /// The spike on the fixture, with its saved progress in `data`, quick settings.
    fn spike(&self, data: &str, extra: &[&str]) -> Command {
        let mut command = command(self.folder.path());
        command
            .arg("--input")
            .arg(self.input())
            .arg("--data")
            .arg(self.folder.path().join(data))
            .args(["--pages", "3", "--invented-dpis", "150", "--dpi", "150"])
            .args(extra);
        command
    }

    fn results(&self, data: &str, run: &str) -> Vec<u8> {
        fs::read(self.folder.path().join(data).join(run).join("results.json")).expect("results")
    }
}

fn command(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_spike-pdf-ocr"));
    command.current_dir(folder);
    command
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

fn succeed(command: &mut Command) -> String {
    let output = command.output().expect("runs");
    let text = text(&output);
    assert!(output.status.success(), "{text}");
    text
}

fn refused(command: &mut Command) -> String {
    let output = command.output().expect("runs");
    let text = text(&output);
    assert!(!output.status.success(), "it succeeded: {text}");
    text
}

#[test]
fn a_stopped_run_resumes_to_the_results_of_an_uninterrupted_one() {
    let fixture = Fixture::new();
    let whole = succeed(&mut fixture.spike("whole", &[]));
    let expected = fixture.results("whole", "run-001");

    // Stopped by an interruption after some pages.
    let stopped = refused(&mut fixture.spike("stopped", &["--stop-after", "9"]));
    assert!(stopped.contains("stopped while"), "{stopped}");
    assert!(
        stopped.contains("run the same command again to resume"),
        "{stopped}"
    );
    let status = succeed(
        command(fixture.folder.path())
            .args(["status", "--data"])
            .arg(fixture.folder.path().join("stopped")),
    );
    assert!(status.contains("done: 9 of 23"), "{status}");
    let resumed = succeed(&mut fixture.spike("stopped", &[]));
    assert!(resumed.contains("9/23 done"), "{resumed}");
    assert_eq!(fixture.results("stopped", "run-001"), expected);

    // Killed outright, at whatever it was doing.
    let mut child = fixture
        .spike("killed", &[])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("starts");
    let unit = fixture
        .folder
        .path()
        .join("killed/run-001/units/invented-p008.json");
    let deadline = Instant::now() + Duration::from_secs(120);
    while !unit.is_file() {
        assert!(Instant::now() < deadline, "no unit appeared");
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().expect("kills the run this test started");
    child.wait().expect("ends");
    succeed(&mut fixture.spike("killed", &[]));
    assert_eq!(fixture.results("killed", "run-001"), expected);

    // From another working folder, with other line-ending and locale settings.
    let elsewhere = tempdir().expect("a folder");
    succeed(
        fixture
            .spike("elsewhere", &["--bars"])
            .current_dir(elsewhere.path())
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "core.autocrlf")
            .env("GIT_CONFIG_VALUE_0", "true")
            .env("LANG", "es_ES.UTF-8"),
    );
    assert_eq!(fixture.results("elsewhere", "run-001"), expected);
    assert!(!expected.contains(&b'\r'));

    // Nothing written or printed names a file or repeats text of a page.
    let written = String::from_utf8(expected).expect("UTF-8");
    for output in [&whole, &stopped, &resumed, &written] {
        assert!(!output.contains(NAME), "{output}");
        assert!(!output.contains("carburador"), "{output}");
    }
    for key in ["\"M01\"", "\"M02\"", "\"invented\"", "mean_confidence"] {
        assert!(written.contains(key), "{key} is missing");
    }
    assert!(!written.contains("_ms"), "timings are not a result");
}

#[test]
fn a_changed_setting_or_input_is_refused_until_restart() {
    let fixture = Fixture::new();
    refused(&mut fixture.spike("data", &["--stop-after", "1"]));

    let message = refused(&mut fixture.spike("data", &["--dpi", "200"]));
    assert!(message.contains("setting dpi"), "{message}");
    assert!(message.contains("--restart"), "{message}");

    fs::remove_file(fixture.input().join(format!("{NAME}-2.PDF"))).expect("removes");
    let message = refused(&mut fixture.spike("data", &[]));
    assert!(message.contains("input M0"), "{message}");

    refused(&mut fixture.spike("data", &["--restart", "--stop-after", "1"]));
    let data = fixture.folder.path().join("data");
    assert!(data.join("run-001/state.json").is_file());
    assert!(data.join("run-002/state.json").is_file());
}

#[test]
fn a_document_that_cannot_be_opened_stops_the_run_by_its_number() {
    let fixture = Fixture::new();
    fs::write(fixture.input().join(format!("{NAME}-bad.pdf")), "not a PDF").expect("writes");
    let message = refused(&mut fixture.spike("data", &[]));
    assert!(message.contains("opening M0"), "{message}");
    assert!(message.contains("pdfium.open"), "{message}");
    assert!(
        message.contains("run the same command again to resume"),
        "{message}"
    );
    assert!(!message.contains(NAME), "{message}");
}
