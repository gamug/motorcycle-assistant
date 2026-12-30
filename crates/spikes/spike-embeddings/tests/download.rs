//! The download command against a local server: no test reaches the model's real host.

mod server;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use server::{Fault, Server, bytes, sha256};
use tempfile::{TempDir, tempdir};

const REVISION: &str = "invented-revision";
const MIB: usize = 1024 * 1024;
const BIG: &str = "onnx/model.onnx";
/// A value that must reach no request: the program must not read the variable.
const TOKEN: &str = "hf_invented_token_that_must_not_be_sent";

fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (BIG, bytes(1, 3 * MIB + 17)),
        ("onnx/tokenizer.json", bytes(2, 100_000)),
        ("config.json", bytes(3, 40)),
    ]
}

struct Fixture {
    folder: TempDir,
    server: Server,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            folder: tempdir().expect("a folder"),
            server: Server::start(REVISION, files()),
        };
        fixture.manifest(REVISION, &files());
        fixture
    }

    /// The manifest says what the server should give.
    fn manifest(&self, revision: &str, files: &[(&str, Vec<u8>)]) {
        let files: Vec<_> = files
            .iter()
            .map(|(path, content)| {
                serde_json::json!({"path": path, "size": content.len(), "sha256": sha256(content)})
            })
            .collect();
        let manifest = serde_json::json!(
            {"base_url": self.server.url(), "revision": revision, "files": files}
        );
        fs::write(self.path("manifest.json"), manifest.to_string()).expect("writes");
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path("model").join(REVISION).join(name)
    }

    fn command(&self, command: &str) -> Command {
        let mut built = Command::new(env!("CARGO_BIN_EXE_spike-embeddings"));
        built
            .arg(command)
            .arg("--data")
            .arg(self.path("data"))
            .env("HF_TOKEN", TOKEN)
            .env("NO_PROXY", "127.0.0.1");
        built
    }

    fn download(&self) -> Command {
        let mut built = self.command("download");
        built
            .arg("--model")
            .arg(self.path("model"))
            .arg("--manifest")
            .arg(self.path("manifest.json"))
            .args(["--retry-wait-ms", "20", "--idle-timeout-ms", "3000"]);
        built
    }

    fn status(&self) -> String {
        succeed(&mut self.command("status"))
    }

    fn assert_complete(&self) {
        for (name, content) in files() {
            let found = fs::read(self.file(name)).expect("the file is there");
            assert_eq!(sha256(&found), sha256(&content), "{name}");
        }
        assert_eq!(self.parts(), Vec::<String>::new(), "partial files left");
    }

    /// The names of the partial files under the model folder.
    fn parts(&self) -> Vec<String> {
        let mut found = Vec::new();
        for folder in ["", "onnx"] {
            let Ok(entries) = fs::read_dir(self.file(folder)) else {
                continue;
            };
            for entry in entries {
                let name = entry.expect("an entry").file_name();
                let name = name.to_string_lossy().into_owned();
                if name.ends_with(".part") || name.ends_with(".new") {
                    found.push(name);
                }
            }
        }
        found
    }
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
    assert!(!output.status.success(), "{text}");
    text
}

#[test]
fn every_file_arrives_and_a_second_run_fetches_nothing() {
    let fixture = Fixture::new();
    let first = succeed(&mut fixture.download());
    fixture.assert_complete();
    assert!(first.contains("fetched 3 of 3 files"), "{first}");
    assert!(!first.contains(TOKEN));
    let requests = fixture.server.requests();
    assert_eq!(requests.len(), 3);
    for request in &requests {
        let request = request.to_ascii_lowercase();
        assert!(!request.contains("authorization"), "{request}");
        assert!(!request.contains(TOKEN), "{request}");
        assert!(!request.contains("cookie"), "{request}");
    }

    let second = succeed(&mut fixture.download());
    assert!(second.contains("fetched 0 of 3 files"), "{second}");
    assert_eq!(fixture.server.requests().len(), 3, "asked again");
    fixture.assert_complete();
    let status = fixture.status();
    assert!(status.contains("run 1: finished"), "{status}");
    assert!(status.contains("done: 3 of 3"), "{status}");
}

#[test]
fn a_stopped_download_resumes_to_the_files_of_an_uninterrupted_one() {
    let fixture = Fixture::new();
    let output = fixture
        .download()
        .args(["--stop-after-bytes", "1000000"])
        .output()
        .expect("runs");
    let stopped = text(&output);
    assert_eq!(output.status.code(), Some(130), "{stopped}");
    assert!(
        stopped.contains("stopped while fetching onnx/model.onnx"),
        "{stopped}"
    );
    assert!(
        stopped.contains("run the same command again to resume"),
        "{stopped}"
    );
    assert!(
        !fixture.file(BIG).exists(),
        "a half file under its final name"
    );
    let part = fixture.parts();
    assert_eq!(part.len(), 1, "{part:?}");
    let have = fs::metadata(fixture.file("onnx").join(&part[0]))
        .expect("size")
        .len();
    assert!(have >= 1_000_000 && have < 3 * MIB as u64, "{have}");
    let status = fixture.status();
    assert!(status.contains("done: 0 of 3"), "{status}");
    assert!(status.contains("was at: onnx/model.onnx"), "{status}");
    assert!(
        status.contains("stopped while: fetching onnx/model.onnx"),
        "{status}"
    );

    succeed(&mut fixture.download());
    fixture.assert_complete();
    let resumed = &fixture.server.requests()[1];
    let range = format!("range: bytes={have}-");
    assert!(resumed.to_ascii_lowercase().contains(&range), "{resumed}");
}

#[test]
fn a_killed_download_resumes_from_what_is_on_disk() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Stall(2 * MIB));
    let mut child = fixture
        .download()
        .args(["--idle-timeout-ms", "60000"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts");
    let started = Instant::now();
    while fixture
        .parts()
        .first()
        .and_then(|part| fs::metadata(fixture.file("onnx").join(part)).ok())
        .is_none_or(|part| part.len() < 2 * MIB as u64)
    {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "no partial file"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let status = fixture.status();
    assert!(status.contains("run 1: running"), "{status}");
    child.kill().expect("kills");
    child.wait().expect("ends");

    succeed(&mut fixture.download());
    fixture.assert_complete();
    let range = format!("range: bytes={}-", 2 * MIB);
    let resumed = &fixture.server.requests()[1];
    assert!(resumed.to_ascii_lowercase().contains(&range), "{resumed}");
}

#[test]
fn a_cut_connection_is_continued_in_the_same_run() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Cut(MIB));
    succeed(&mut fixture.download());
    fixture.assert_complete();
    let range = format!("range: bytes={MIB}-");
    let continued = &fixture.server.requests()[1];
    assert!(
        continued.to_ascii_lowercase().contains(&range),
        "{continued}"
    );
}

#[test]
fn a_server_that_ignores_the_range_gives_the_whole_file_again() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Cut(MIB));
    fixture.server.fault(BIG, Fault::IgnoreRange);
    succeed(&mut fixture.download());
    fixture.assert_complete();
}

#[test]
fn a_range_that_starts_elsewhere_is_not_appended() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Cut(MIB));
    fixture.server.fault(BIG, Fault::WrongRange);
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.range"), "{failed}");
    succeed(&mut fixture.download());
    fixture.assert_complete();
}

#[test]
fn a_wrong_checksum_is_refused_and_leaves_no_file() {
    let fixture = Fixture::new();
    fixture.server.serve(BIG, bytes(9, 3 * MIB + 17));
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("checksum"), "{failed}");
    assert!(failed.contains("run the same command again"), "{failed}");
    assert!(!fixture.file(BIG).exists());
    assert_eq!(fixture.parts(), Vec::<String>::new());
    assert!(fixture.status().contains("done: 0 of 3"));

    fixture.server.serve(BIG, files()[0].1.clone());
    succeed(&mut fixture.download());
    fixture.assert_complete();
}

#[test]
fn a_file_longer_than_pinned_is_refused() {
    let fixture = Fixture::new();
    fixture.server.serve(BIG, bytes(1, 4 * MIB));
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.size"), "{failed}");
    assert!(!fixture.file(BIG).exists());
    assert_eq!(fixture.parts(), Vec::<String>::new());
}

#[test]
fn a_body_that_ends_short_is_continued_from_where_it_ended() {
    for fault in [Fault::Short(MIB), Fault::ShortUnannounced(MIB)] {
        let fixture = Fixture::new();
        fixture.server.fault(BIG, fault);
        succeed(&mut fixture.download());
        fixture.assert_complete();
        let range = format!("range: bytes={MIB}-");
        let continued = &fixture.server.requests()[1];
        assert!(
            continued.to_ascii_lowercase().contains(&range),
            "{continued}"
        );
    }
}

#[test]
fn short_bodies_that_bring_nothing_end_the_run_and_keep_the_partial_file() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Short(MIB));
    for _ in 0..4 {
        fixture.server.fault(BIG, Fault::Short(0));
    }
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.short"), "{failed}");
    assert_eq!(fixture.server.requests().len(), 5);
    let part = fixture.parts();
    assert_eq!(part.len(), 1, "{part:?}");
    let kept = fs::metadata(fixture.file("onnx").join(&part[0])).expect("there");
    assert_eq!(kept.len(), MIB as u64);
}

#[test]
fn a_file_shorter_than_pinned_is_refused() {
    let fixture = Fixture::new();
    fixture.server.serve(BIG, bytes(1, MIB));
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.size"), "{failed}");
    assert_eq!(fixture.parts(), Vec::<String>::new());
}

#[test]
fn an_announced_length_that_is_not_the_pinned_one_is_refused_at_once() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Overstated);
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.size"), "{failed}");
    assert!(!fixture.file(BIG).exists());
}

#[test]
fn a_file_of_another_length_that_is_not_announced_is_refused() {
    for length in [MIB, 4 * MIB] {
        let fixture = Fixture::new();
        fixture.server.serve(BIG, bytes(9, length));
        fixture.server.fault(BIG, Fault::NoLength);
        let failed = refused(&mut fixture.download());
        assert!(failed.contains("model.size"), "{failed}");
        // A body that is too long is seen in the answer itself. A short one is asked for again,
        // and the server holds no more.
        let asked = if length < files()[0].1.len() { 2 } else { 1 };
        assert_eq!(fixture.server.requests().len(), asked);
        assert!(!fixture.file(BIG).exists());
        assert_eq!(fixture.parts(), Vec::<String>::new());
    }
}

#[test]
fn a_server_with_less_than_the_partial_file_is_refused_and_the_part_dropped() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Cut(MIB));
    fixture.server.fault(BIG, Fault::Status(416));
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.size"), "{failed}");
    assert_eq!(fixture.parts(), Vec::<String>::new());
    succeed(&mut fixture.download());
    fixture.assert_complete();
}

#[test]
fn a_changed_revision_or_checksum_is_refused_until_restart() {
    let fixture = Fixture::new();
    succeed(&mut fixture.download());

    fixture.manifest("another-revision", &files());
    let refusal = refused(&mut fixture.download());
    assert!(refusal.contains("different version revision"), "{refusal}");
    assert!(refusal.contains("--restart"), "{refusal}");

    let mut changed = files();
    changed[2].1 = bytes(4, 40);
    fixture.manifest(REVISION, &changed);
    let refusal = refused(&mut fixture.download());
    assert!(refusal.contains("different input config.json"), "{refusal}");
    assert_eq!(fixture.server.requests().len(), 3, "a refused run asked");

    // `--restart` begins run 2 and is stopped; run again it continues that run and says so.
    fixture.server.serve("config.json", changed[2].1.clone());
    let mut restarted = fixture.download();
    restarted.arg("--restart");
    fixture.server.fault("config.json", Fault::Status(404));
    refused(&mut restarted);
    let again = succeed(&mut restarted);
    assert!(again.contains("continuing run-002"), "{again}");
    // The two files that did not change are checked, not fetched.
    assert!(again.contains("fetched 1 of 3 files"), "{again}");
    assert_eq!(
        fs::read(fixture.file("config.json")).expect("there"),
        changed[2].1
    );
    assert!(fixture.path("data/download/run-001/state.json").exists());
    assert!(fixture.status().contains("run 2: finished"));
}

#[test]
fn a_finished_file_that_is_lost_or_damaged_is_fetched_again() {
    let fixture = Fixture::new();
    succeed(&mut fixture.download());
    fs::remove_file(fixture.file("config.json")).expect("removes");
    let mut damaged = fs::read(fixture.file(BIG)).expect("reads");
    damaged[10] ^= 1;
    fs::write(fixture.file(BIG), damaged).expect("writes");

    let again = succeed(&mut fixture.download());
    assert!(again.contains("fetched 2 of 3 files"), "{again}");
    fixture.assert_complete();
    assert_eq!(fixture.server.requests().len(), 5);
}

#[test]
fn a_lost_file_is_not_counted_as_done_while_it_cannot_be_fetched() {
    let fixture = Fixture::new();
    succeed(&mut fixture.download());
    fs::remove_file(fixture.file("config.json")).expect("removes");
    fixture.server.fault("config.json", Fault::Status(404));
    refused(&mut fixture.download());
    let status = fixture.status();
    assert!(status.contains("run 1: stopped"), "{status}");
    assert!(status.contains("done: 2 of 3"), "{status}");
}

#[test]
fn many_cuts_are_continued_as_long_as_each_brings_more() {
    let fixture = Fixture::new();
    for _ in 0..8 {
        fixture.server.fault(BIG, Fault::Cut(MIB / 4));
    }
    succeed(&mut fixture.download());
    fixture.assert_complete();
    assert_eq!(fixture.server.requests().len(), 11);
}

#[test]
fn the_wait_before_asking_again_grows() {
    let fixture = Fixture::new();
    for _ in 0..4 {
        fixture.server.fault(BIG, Fault::Cut(0));
    }
    let started = Instant::now();
    refused(fixture.download().args(["--retry-wait-ms", "300"]));
    // 300, 600 and 1200 ms.
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(2_100), "{waited:?}");
}

#[test]
fn a_stale_partial_file_that_is_too_long_is_fetched_from_the_start() {
    let fixture = Fixture::new();
    let content = &files()[0].1;
    let part = fixture
        .file("onnx")
        .join(format!("model.onnx.{}.part", &sha256(content)[..8]));
    fs::create_dir_all(fixture.file("onnx")).expect("creates");
    fs::write(&part, bytes(5, 4 * MIB)).expect("writes");
    succeed(&mut fixture.download());
    fixture.assert_complete();
}

#[test]
fn a_whole_partial_file_is_checked_without_asking() {
    let fixture = Fixture::new();
    let content = &files()[0].1;
    let part = fixture
        .file("onnx")
        .join(format!("model.onnx.{}.part", &sha256(content)[..8]));
    fs::create_dir_all(fixture.file("onnx")).expect("creates");
    fs::write(&part, content).expect("writes");
    let done = succeed(&mut fixture.download());
    assert!(done.contains("fetched 2 of 3 files"), "{done}");
    fixture.assert_complete();
}

#[test]
fn the_limit_is_on_time_without_progress_not_on_the_whole_download() {
    let fixture = Fixture::new();
    // Eight pieces 300 ms apart take longer than the limit of one second.
    fixture
        .server
        .fault(BIG, Fault::Trickle(Duration::from_millis(300)));
    let started = Instant::now();
    succeed(fixture.download().args(["--idle-timeout-ms", "1000"]));
    assert!(
        started.elapsed() > Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    fixture.assert_complete();
    assert_eq!(fixture.server.requests().len(), 3, "a retry hid the limit");
}

#[test]
fn a_silent_server_is_given_up_after_the_limit_and_asked_again() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Stall(MIB));
    let started = Instant::now();
    succeed(fixture.download().args(["--idle-timeout-ms", "500"]));
    assert!(started.elapsed() < Duration::from_secs(20));
    fixture.assert_complete();
    let range = format!("range: bytes={MIB}-");
    let continued = &fixture.server.requests()[1];
    assert!(
        continued.to_ascii_lowercase().contains(&range),
        "{continued}"
    );
}

#[test]
fn a_server_that_never_gives_more_ends_the_run_after_bounded_attempts() {
    let fixture = Fixture::new();
    for _ in 0..10 {
        fixture.server.fault(BIG, Fault::Cut(0));
    }
    let failed = refused(&mut fixture.download());
    assert!(
        failed.contains("stopped while fetching onnx/model.onnx"),
        "{failed}"
    );
    assert!(failed.contains("model.stream"), "{failed}");
    assert_eq!(fixture.server.requests().len(), 4);
}

#[test]
fn a_busy_server_is_asked_again_and_a_refusal_is_not() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Status(503));
    fixture.server.fault(BIG, Fault::Status(429));
    succeed(&mut fixture.download());
    assert_eq!(fixture.server.requests().len(), 5);

    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Status(404));
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.http.404"), "{failed}");
    assert_eq!(fixture.server.requests().len(), 1);
    assert!(!fixture.file(BIG).exists());
}

#[test]
fn a_file_that_cannot_be_put_in_place_is_not_marked_done() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.file(BIG)).expect("a folder where the file goes");
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("saving onnx/model.onnx"), "{failed}");
    assert!(fixture.status().contains("done: 0 of 3"));
}

#[test]
fn progress_is_shown_as_plain_lines_or_as_a_bar() {
    let fixture = Fixture::new();
    fixture
        .server
        .fault(BIG, Fault::Trickle(Duration::from_millis(100)));
    let plain = succeed(
        fixture
            .download()
            .args(["--no-bars", "--progress-interval-ms", "20"]),
    );
    assert!(plain.contains("progress: 0/4 done"), "{plain}");
    assert!(plain.contains("progress: 4/4 done"), "{plain}");
    assert!(
        plain.contains("now fetching onnx/model.onnx (MiB)"),
        "{plain}"
    );
    // The count moves while one file arrives.
    assert!(plain.contains("progress: 2/4 done"), "{plain}");
    assert!(!plain.contains('\x1b'));

    // Checking the files already there is a long step too.
    let checked = succeed(fixture.download().arg("--no-bars"));
    assert!(
        checked.contains("now checking config.json (MiB)"),
        "{checked}"
    );
    assert!(checked.contains("progress: 4/4 done"), "{checked}");

    let bar = succeed(fixture.download().arg("--bars"));
    assert!(bar.contains('\x1b'), "{bar}");
}

#[test]
fn a_stop_while_a_fetched_file_is_checked_leaves_it_to_be_checked_again() {
    let fixture = Fixture::new();
    let all = (3 * MIB + 17).to_string();
    let output = fixture
        .download()
        .args(["--stop-after-bytes", &all])
        .output()
        .expect("runs");
    let stopped = text(&output);
    assert_eq!(output.status.code(), Some(130), "{stopped}");
    assert!(
        stopped.contains("stopped while checking onnx/model.onnx"),
        "{stopped}"
    );
    assert!(!fixture.file(BIG).exists(), "in place before its check");
    let done = succeed(&mut fixture.download());
    assert!(done.contains("fetched 2 of 3 files"), "{done}");
    fixture.assert_complete();
}

/// The length of the one partial file.
fn kept(fixture: &Fixture) -> u64 {
    let part = fixture.parts();
    assert_eq!(part.len(), 1, "{part:?}");
    fs::metadata(fixture.file("onnx").join(&part[0]))
        .expect("there")
        .len()
}

#[test]
fn a_whole_file_in_answer_to_a_range_replaces_the_partial_file_only_when_good() {
    for (whole, why) in [
        // Short, then no answer that helps.
        (bytes(1, 10), "model.http.404"),
        (bytes(9, 3 * MIB + 17), "model.checksum"),
        (bytes(9, 4 * MIB), "model.size"),
    ] {
        let fixture = Fixture::new();
        fixture.server.fault(BIG, Fault::Cut(MIB));
        fixture.server.fault(BIG, Fault::Whole(whole));
        if why == "model.http.404" {
            fixture.server.fault(BIG, Fault::Status(404));
        }
        let failed = refused(&mut fixture.download());
        assert!(failed.contains(why), "{failed}");
        assert_eq!(kept(&fixture), MIB as u64, "{why}");
        succeed(&mut fixture.download());
        fixture.assert_complete();
    }
}

#[test]
fn a_stop_while_a_whole_file_replaces_a_partial_one_keeps_the_partial_one() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Cut(MIB));
    fixture.server.fault(BIG, Fault::IgnoreRange);
    let stop = (MIB + 1000).to_string();
    let output = fixture
        .download()
        .args(["--stop-after-bytes", &stop])
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(130), "{}", text(&output));
    assert_eq!(kept(&fixture), MIB as u64);
}

#[test]
fn requests_that_bring_nothing_are_four_in_all() {
    let fixture = Fixture::new();
    for _ in 0..20 {
        fixture.server.fault(BIG, Fault::Status(503));
    }
    let failed = refused(&mut fixture.download());
    assert!(failed.contains("model.http.503"), "{failed}");
    assert_eq!(fixture.server.requests().len(), 4);
}

#[test]
fn a_manifest_that_reaches_outside_the_model_folder_is_refused() {
    let paths = [
        "../out",
        "onnx/../../out",
        "..\\out",
        "/out",
        "C:/out",
        "C:out",
        "",
    ];
    let revisions = ["..", ".", "a/b", "a\\b", "/r", "C:r", ""];
    let cases = paths
        .map(|path| (REVISION, path))
        .into_iter()
        .chain(revisions.map(|revision| (revision, "config.json")));
    for (revision, path) in cases {
        let fixture = Fixture::new();
        fixture.manifest(revision, &[(path, bytes(3, 40))]);
        let failed = refused(&mut fixture.download());
        assert!(
            failed.contains("reading the manifest (a path leaves"),
            "{revision:?} {path:?}: {failed}"
        );
        assert!(fixture.server.requests().is_empty());
        assert!(!fixture.path("model").exists());
    }
}

#[test]
fn a_model_folder_in_use_by_another_run_is_left_alone() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.path("model")).expect("creates");
    let lock = fs::File::create(fixture.path("model").join("lock")).expect("creates");
    lock.try_lock().expect("locks");
    let failed = refused(&mut fixture.download());
    assert!(
        failed.contains("another run is using the model folder"),
        "{failed}"
    );
    assert!(fixture.server.requests().is_empty());
    drop(lock);
    succeed(&mut fixture.download());
    fixture.assert_complete();
}

/// A manifest of one file large enough that hashing it takes many progress intervals.
fn large(fixture: &Fixture) -> Vec<u8> {
    let content = bytes(7, 64 * MIB);
    fixture.manifest(REVISION, &[("model.bin", content.clone())]);
    fs::create_dir_all(fixture.file("")).expect("creates");
    content
}

/// The plain lines of a run, one every millisecond.
fn lines(fixture: &Fixture) -> String {
    succeed(
        fixture
            .download()
            .args(["--no-bars", "--progress-interval-ms", "1"]),
    )
}

#[test]
fn the_count_moves_while_a_file_already_there_is_checked() {
    let fixture = Fixture::new();
    let content = large(&fixture);
    fs::write(fixture.file("model.bin"), content).expect("writes");
    let said = lines(&fixture);
    let moved = (1..64).any(|done| said.contains(&format!("progress: {done}/64 done")));
    assert!(moved, "{said}");
}

#[test]
fn progress_moves_while_a_fetched_file_is_checked() {
    let fixture = Fixture::new();
    let content = large(&fixture);
    let part = format!("model.bin.{}.part", &sha256(&content)[..8]);
    fs::write(fixture.file(&part), content).expect("writes");
    let said = lines(&fixture);
    let moved = (1..64).any(|done| said.contains(&format!("(MiB, {done} of 64)")));
    assert!(moved, "{said}");
}

/// The partial file of the big file, and where a whole file sent in its place goes.
fn partial(fixture: &Fixture) -> (PathBuf, PathBuf) {
    let name = format!("model.onnx.{}.part", &sha256(&files()[0].1)[..8]);
    let part = fixture.file("onnx").join(name);
    let mut new = part.clone().into_os_string();
    new.push(".new");
    (part, new.into())
}

#[test]
fn a_replacement_left_behind_is_removed_unless_it_is_the_pinned_file() {
    // Unfinished, and whole but with another content.
    for left in [bytes(9, 100), bytes(9, 3 * MIB + 17)] {
        let fixture = Fixture::new();
        let (part, new) = partial(&fixture);
        fs::create_dir_all(fixture.file("onnx")).expect("creates");
        fs::write(&part, &files()[0].1[..MIB]).expect("writes");
        fs::write(&new, left).expect("writes");
        succeed(&mut fixture.download());
        fixture.assert_complete();
        let range = format!("range: bytes={MIB}-");
        let continued = &fixture.server.requests()[0];
        assert!(
            continued.to_ascii_lowercase().contains(&range),
            "{continued}"
        );
    }
}

#[test]
fn a_stop_while_a_whole_replacement_is_checked_keeps_it_for_the_next_run() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Cut(MIB));
    fixture.server.fault(BIG, Fault::IgnoreRange);
    let all = (4 * MIB + 17).to_string();
    let output = fixture
        .download()
        .args(["--stop-after-bytes", &all])
        .output()
        .expect("runs");
    let stopped = text(&output);
    assert_eq!(output.status.code(), Some(130), "{stopped}");
    assert!(
        stopped.contains("stopped while checking onnx/model.onnx"),
        "{stopped}"
    );
    let (part, new) = partial(&fixture);
    assert_eq!(fs::metadata(&part).expect("kept").len(), MIB as u64);
    assert_eq!(fs::read(&new).expect("kept"), files()[0].1);
    let done = succeed(&mut fixture.download());
    assert!(done.contains("fetched 2 of 3 files"), "{done}");
    fixture.assert_complete();
    // Two for the big file before the stop, none for it after.
    assert_eq!(fixture.server.requests().len(), 4);
}

#[test]
fn a_second_run_is_refused_while_the_first_one_downloads() {
    let fixture = Fixture::new();
    fixture.server.fault(BIG, Fault::Stall(MIB));
    let mut first = fixture
        .download()
        .args(["--idle-timeout-ms", "60000"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starts");
    let started = Instant::now();
    while fixture.server.requests().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(30), "no request");
        thread::sleep(Duration::from_millis(20));
    }
    let mut second = fixture.download();
    second.arg("--data").arg(fixture.path("other-data"));
    let output = second.output().expect("runs");
    first.kill().expect("kills");
    first.wait().expect("ends");
    let message = text(&output);
    assert!(!output.status.success(), "{message}");
    assert!(
        message.contains("another run is using the model folder"),
        "{message}"
    );
    assert_eq!(fixture.server.requests().len(), 1);
}

#[test]
fn an_unknown_argument_is_refused_without_repeating_it() {
    let fixture = Fixture::new();
    let failed = refused(fixture.download().arg("--secret-thing"));
    assert!(failed.contains("unknown argument"), "{failed}");
    assert!(!failed.contains("secret-thing"));
    assert!(!fixture.file(BIG).exists());
    assert_eq!(fixture.server.requests().len(), 0);
}
