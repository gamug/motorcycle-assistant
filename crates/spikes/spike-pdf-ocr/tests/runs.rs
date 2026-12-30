//! The long-process rules, on the program itself. The input folder holds only copies of the
//! invented PDF, never a manual.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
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
    // Hashing and opening the manuals shows progress of its own.
    assert!(whole.contains("now hashing a manual"), "{whole}");
    assert!(whole.contains("now opening M02"), "{whole}");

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
    // A finished unit whose file is lost or spoiled is done again.
    let units = fixture.folder.path().join("stopped/run-001/units");
    fs::remove_file(units.join("invented-p001.json")).expect("removes");
    fs::write(units.join("invented-p002.json"), "{").expect("spoils");
    let resumed = succeed(&mut fixture.spike("stopped", &[]));
    assert!(resumed.contains("7/23 done"), "{resumed}");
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

    // From another working folder, with the other line ending in the one text file the program
    // reads: the tag beside the PDFium library. Its other inputs are binary.
    let elsewhere = tempdir().expect("a folder");
    let library = crlf_pdfium(elsewhere.path());
    succeed(
        fixture
            .spike("elsewhere", &["--bars"])
            .current_dir(elsewhere.path())
            .arg("--pdfium")
            .arg(&library),
    );
    assert_eq!(fixture.results("elsewhere", "run-001"), expected);
    // And a run saved with one line ending continues with the other.
    succeed(fixture.spike("whole", &[]).arg("--pdfium").arg(&library));
    assert_eq!(fixture.results("whole", "run-001"), expected);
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
    // Only these names are in a result, so no timing is.
    let allowed = "accented accented_found accented_total accuracy capped char_percent chars \
                   counts digits documents dpi duplicates files_skipped image_percent images \
                   invented kind languages letters lines lines_kept lines_total low_words M01 \
                   M02 mean_confidence needs_ocr numbers_found numbers_total ocr page pages \
                   pages_total sha256 text text_accuracy unmapped words";
    let allowed: BTreeSet<&str> = allowed.split_whitespace().collect();
    let mut names = BTreeSet::new();
    keys(&serde_json::from_str(&written).expect("JSON"), &mut names);
    let unknown: Vec<&String> = names
        .iter()
        .filter(|name| !allowed.contains(name.as_str()))
        .collect();
    assert!(unknown.is_empty(), "not a result: {unknown:?}");
}

/// Every name of every object in a JSON value.
fn keys(value: &Value, into: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            for (name, value) in object {
                into.insert(name.clone());
                keys(value, into);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| keys(item, into)),
        _ => {}
    }
}

/// A copy of the PDFium library whose tag file ends its line with CR and LF.
fn crlf_pdfium(folder: &Path) -> PathBuf {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/pdfium");
    let library = folder.join("pdfium.dll");
    fs::copy(vendor.join("pdfium.dll"), &library).expect("copies");
    let tag = fs::read_to_string(vendor.join(".tag")).expect("the tag");
    fs::write(folder.join(".tag"), format!("{}\r\n", tag.trim())).expect("writes");
    library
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

    // The same command again continues the run it began.
    let again = refused(&mut fixture.spike("data", &["--restart", "--stop-after", "1"]));
    assert!(again.contains("continuing run-002"), "{again}");
    assert!(again.contains("1/20 done"), "{again}");
    assert!(!data.join("run-003").exists(), "{again}");
    assert_eq!(done(&data.join("run-002")).len(), 2);
}

/// The finished units of a run, as its state file has them.
fn done(run: &Path) -> Vec<String> {
    let state: Value =
        serde_json::from_slice(&fs::read(run.join("state.json")).expect("the state"))
            .expect("JSON");
    let done = state["done"].as_object().expect("the finished units");
    done.keys().cloned().collect()
}

#[test]
fn a_unit_whose_file_cannot_be_written_is_not_marked_done() {
    let fixture = Fixture::new();
    refused(&mut fixture.spike("data", &["--stop-after", "1"]));
    let run = fixture.folder.path().join("data/run-001");
    // A folder where the temporary file of the second unit goes.
    fs::create_dir(run.join("units/invented-p002.json.tmp")).expect("creates");
    let message = refused(&mut fixture.spike("data", &[]));
    assert!(message.contains("invented page 2 (saving"), "{message}");
    assert_eq!(done(&run), ["invented-p001"]);
}

#[test]
fn a_changed_pdfium_library_is_refused() {
    let fixture = Fixture::new();
    refused(&mut fixture.spike("data", &["--stop-after", "1"]));
    // The same tag, another file: bytes after the program do not stop it loading.
    let folder = tempdir().expect("a folder");
    let library = crlf_pdfium(folder.path());
    let mut bytes = fs::read(&library).expect("reads");
    bytes.push(0);
    fs::write(&library, bytes).expect("writes");
    let message = refused(fixture.spike("data", &[]).arg("--pdfium").arg(&library));
    assert!(message.contains("version pdfium.dll"), "{message}");
}

/// One page of 30 characters that the font maps to the private use area, so they mean nothing.
fn unmapped_pdf() -> Vec<u8> {
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
                /CMapName /Invented def /CMapType 2 def\n\
                1 begincodespacerange <00> <FF> endcodespacerange\n\
                1 beginbfchar <61> <E000> endbfchar\n\
                endcmap CMapName currentdict /CMap defineresource pop end end";
    let text = format!("BT /F1 11 Tf 40 500 Td ({}) Tj ET", "a".repeat(30));
    let stream = |data: &str| format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len());
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 420 595] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_owned(),
        stream(&text),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 6 0 R >>".to_owned(),
        stream(cmap),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    for (index, object) in objects.iter().enumerate() {
        pdf += &format!("{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    pdf += "trailer\n<< /Root 1 0 R >>\n%%EOF\n";
    pdf.into_bytes()
}

#[test]
fn a_page_of_characters_without_meaning_is_read_with_ocr() {
    let fixture = Fixture::new();
    for entry in fs::read_dir(fixture.input()).expect("lists") {
        fs::remove_file(entry.expect("an entry").path()).expect("removes");
    }
    fs::write(fixture.input().join("unmapped.pdf"), unmapped_pdf()).expect("writes");
    succeed(&mut fixture.spike("data", &[]));
    let results: Value = serde_json::from_slice(&fixture.results("data", "run-001")).expect("JSON");
    let page = &results["documents"]["M01"]["pages"][0];
    assert_eq!(page["text"]["chars"], 30, "{page}");
    assert_eq!(page["text"]["unmapped"], 30, "{page}");
    assert_eq!(page["needs_ocr"], true, "{page}");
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
