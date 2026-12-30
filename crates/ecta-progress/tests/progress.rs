//! The long-process rules of the constitution, as the shared helper keeps them.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ecta_progress::{
    Bars, Identity, Interrupt, OpenError, Progress, Run, status, take_bars_flag, write_atomic,
};
use tempfile::tempdir;

fn identity(dpi: &str) -> Identity {
    let map = |key: &str, value: &str| BTreeMap::from([(key.to_owned(), value.to_owned())]);
    Identity {
        inputs: map("M01", "aaaa"),
        versions: map("tool", "1.0"),
        settings: map("dpi", dpi),
    }
}

/// An output that a test can read while the reporter still holds it.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Shared {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().expect("the lock").clone()).expect("UTF-8")
    }
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the lock").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn bars_follow_the_terminal_unless_a_switch_says_otherwise() {
    assert!(Bars::Auto.visible(true));
    assert!(!Bars::Auto.visible(false));
    assert!(Bars::On.visible(false));
    assert!(!Bars::Off.visible(true));

    let mut args = vec!["--bars".to_owned(), "x".to_owned(), "--no-bars".to_owned()];
    assert_eq!(take_bars_flag(&mut args), Bars::Off);
    assert_eq!(args, ["x"]);
    assert_eq!(take_bars_flag(&mut args), Bars::Auto);
}

#[test]
fn an_atomic_write_replaces_the_file_and_leaves_no_temporary_one() {
    let folder = tempdir().expect("a folder");
    let file = folder.path().join("out.json");
    write_atomic(&file, b"first").expect("writes");
    write_atomic(&file, b"second").expect("writes");
    assert_eq!(fs::read(&file).expect("reads"), b"second");
    assert_eq!(fs::read_dir(folder.path()).expect("lists").count(), 1);
}

/// A second name for the old file keeps its content only when the new content arrives as another
/// file, renamed over it. A write into the file itself would change both names.
#[test]
fn an_atomic_write_never_writes_into_the_file_it_replaces() {
    let folder = tempdir().expect("a folder");
    let file = folder.path().join("out.json");
    let old = folder.path().join("old");
    write_atomic(&file, b"first").expect("writes");
    fs::hard_link(&file, &old).expect("links");
    write_atomic(&file, b"second").expect("writes");
    assert_eq!(fs::read(&file).expect("reads"), b"second");
    assert_eq!(fs::read(&old).expect("reads"), b"first");
}

#[test]
fn a_changed_tool_version_stops_the_run() {
    let root = tempdir().expect("a folder");
    drop(Run::open(root.path(), identity("300"), false).expect("opens"));
    let mut newer = identity("300");
    newer.versions.insert("tool".to_owned(), "2.0".to_owned());
    match Run::open(root.path(), newer, false) {
        Err(OpenError::Changed(what)) => assert_eq!(what, ["version tool"]),
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
}

/// One unit took one second in this process and two are left, so two seconds. The unit finished
/// before the process started says nothing about its speed.
#[test]
fn the_time_left_follows_the_pace_of_this_process() {
    let out = Shared::default();
    let progress = Progress::plain(Some(4), 1, Duration::from_secs(60), out.clone());
    std::thread::sleep(Duration::from_millis(1050));
    progress.advance();
    progress.finish();
    let text = out.text();
    let last = text.lines().last().expect("a line");
    assert!(last.contains("2/4 done"), "{text}");
    assert!(last.contains("time left 00:00:02"), "{text}");
}

#[test]
fn a_second_run_continues_and_skips_finished_units() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.start("M01-p001").expect("starts");
    run.finish("M01-p001", BTreeMap::from([("ms".to_owned(), 7)]))
        .expect("finishes");
    run.start("M01-p002").expect("starts");
    let folder = run.folder().to_owned();
    drop(run);

    let run = Run::open(root.path(), identity("300"), false).expect("resumes");
    assert_eq!(run.folder(), folder);
    assert!(run.is_done("M01-p001"));
    assert!(!run.is_done("M01-p002"));
    assert_eq!(run.done_count(), 1);
}

#[test]
fn a_changed_setting_stops_the_run_and_only_restart_begins_a_new_folder() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.finish("a", BTreeMap::new()).expect("finishes");
    let first = run.folder().to_owned();
    drop(run);

    match Run::open(root.path(), identity("200"), false) {
        Err(OpenError::Changed(what)) => assert_eq!(what, ["setting dpi"]),
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
    let restarted = Run::open(root.path(), identity("200"), true).expect("starts over");
    assert_ne!(restarted.folder(), first);
    assert_eq!(restarted.done_count(), 0);
    assert!(first.join("state.json").is_file(), "finished work is kept");
}

/// The command that was interrupted, `--restart` included, continues when run again.
#[test]
fn restart_given_again_continues_the_unfinished_run_it_began() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.finish("a", BTreeMap::new()).expect("finishes");
    run.complete().expect("completes");
    drop(run);

    let mut run = Run::open(root.path(), identity("300"), true).expect("starts over");
    assert_eq!(run.done_count(), 0, "a finished run is left alone");
    run.finish("a", BTreeMap::new()).expect("finishes");
    let second = run.folder().to_owned();
    drop(run);

    let run = Run::open(root.path(), identity("300"), true).expect("continues");
    assert_eq!(run.restart_continued(), Some(2), "it can be said");
    assert_eq!(run.folder(), second);
    assert!(run.is_done("a"), "finished work is not repeated");
}

/// A run stopped between making its folder and saving its first state has done nothing.
#[test]
fn restart_takes_the_newest_folder_when_no_state_was_saved_in_it() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.complete().expect("completes");
    drop(run);
    let empty = root.path().join("run-002");
    fs::create_dir(&empty).expect("creates");
    let run = Run::open(root.path(), identity("300"), true).expect("opens");
    assert_eq!(run.folder(), empty);
    assert_eq!(run.restart_continued(), None, "nothing to continue");
}

#[test]
fn a_finished_run_with_a_unit_to_redo_is_no_longer_finished() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.finish("a", BTreeMap::new()).expect("finishes");
    run.complete().expect("completes");
    run.redo("a").expect("forgets");
    drop(run);
    let text = status(root.path());
    assert!(text.contains("stopped before the end"), "{text}");
}

#[test]
fn a_unit_can_be_marked_to_be_done_again() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.finish("a", BTreeMap::new()).expect("finishes");
    run.finish("b", BTreeMap::new()).expect("finishes");
    run.redo("a").expect("forgets");
    drop(run);
    let run = Run::open(root.path(), identity("300"), false).expect("resumes");
    assert!(!run.is_done("a"));
    assert!(run.is_done("b"));
}

#[test]
fn a_state_that_cannot_be_read_is_not_said_to_be_unwritable() {
    let root = tempdir().expect("a folder");
    drop(Run::open(root.path(), identity("300"), false).expect("opens"));
    let state = root.path().join("run-001/state.json");
    fs::remove_file(&state).expect("removes");
    fs::create_dir(&state).expect("a folder where the file was");
    let message = match Run::open(root.path(), identity("300"), false) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("opened"),
    };
    assert!(message.contains("cannot be read"), "{message}");
    assert!(message.contains("--restart"), "{message}");
    Run::open(root.path(), identity("300"), true).expect("restart begins a new folder");
}

/// Windows refuses to rename over a file that another program holds without sharing deletion.
#[cfg(windows)]
#[test]
fn an_atomic_write_waits_for_a_program_that_is_reading_the_file() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    let folder = tempdir().expect("a folder");
    let file = folder.path().join("out.json");
    write_atomic(&file, b"first").expect("writes");
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .open(&file)
        .expect("opens");
    let reading = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(reader);
    });
    let written = write_atomic(&file, b"second");
    reading.join().expect("ends");
    written.expect("writes once the reader has finished");
    assert_eq!(fs::read(&file).expect("reads"), b"second");
}

#[test]
fn a_bar_keeps_the_time_moving_during_a_long_item() {
    let out = Shared::default();
    let progress = Progress::bar_to(Some(2), 0, out.clone());
    progress.begin("M02 page 1");
    std::thread::sleep(Duration::from_millis(2300));
    let text = out.text();
    progress.finish();
    assert!(text.contains("elapsed 00:00:02"), "{text}");
}

#[test]
fn two_runs_cannot_share_a_folder() {
    let root = tempdir().expect("a folder");
    let run = Run::open(root.path(), identity("300"), false).expect("opens");
    assert!(matches!(
        Run::open(root.path(), identity("300"), false),
        Err(OpenError::Busy)
    ));
    drop(run);
}

#[test]
fn the_status_says_what_finished_what_runs_and_what_is_left() {
    let root = tempdir().expect("a folder");
    assert!(status(root.path()).contains("no run"));
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    run.set_total(3).expect("sets");
    run.finish("a", BTreeMap::new()).expect("finishes");
    run.start("b").expect("starts");
    let text = status(root.path());
    for part in ["running", "done: 1 of 3", "left: 2", "now: b"] {
        assert!(text.contains(part), "{part} is missing in {text}");
    }
    drop(run);
    assert!(status(root.path()).contains("stopped"));
}

#[test]
fn a_stop_names_the_step_and_how_to_resume() {
    let root = tempdir().expect("a folder");
    let mut run = Run::open(root.path(), identity("300"), false).expect("opens");
    let message = run.stop("reading M01 page 2");
    assert!(message.contains("reading M01 page 2"), "{message}");
    assert!(message.contains("run the same command again to resume"));
    drop(run);
    assert!(status(root.path()).contains("reading M01 page 2"));
}

#[test]
fn plain_lines_show_counts_times_and_the_item_at_a_steady_interval() {
    let out = Shared::default();
    let progress = Progress::plain(Some(4), 1, Duration::from_millis(20), out.clone());
    progress.begin("M01 page 2");
    std::thread::sleep(Duration::from_millis(120));
    let during = out.text();
    assert!(during.lines().count() >= 2, "no steady lines: {during}");
    assert!(during.contains("1/4 done"), "{during}");
    assert!(during.contains("elapsed 00:00:00"), "{during}");
    assert!(during.contains("time left unknown"), "{during}");
    assert!(during.contains("now M01 page 2"), "{during}");
    progress.advance();
    progress.finish();
    let all = out.text();
    assert!(all.lines().last().expect("a line").contains("2/4 done"));
}

#[test]
fn an_unknown_total_is_not_invented() {
    let out = Shared::default();
    let progress = Progress::plain(None, 0, Duration::from_secs(60), out.clone());
    progress.advance();
    progress.finish();
    let text = out.text();
    assert!(text.contains("1 done, total unknown"), "{text}");
    assert!(text.contains("time left unknown"), "{text}");
}

#[test]
fn a_forced_bar_is_drawn_without_a_terminal() {
    let out = Shared::default();
    let progress = Progress::bar_to(Some(2), 0, out.clone());
    progress.begin("M02 page 1");
    progress.advance();
    progress.finish();
    let text = out.text();
    assert!(text.contains("1/2 done"), "{text}");
    assert!(text.contains("M02 page 1"), "{text}");
    assert!(text.contains("elapsed"), "{text}");
    assert!(text.contains("time left"), "{text}");
}

#[tokio::test]
async fn an_interruption_is_seen_by_whoever_waits_for_it() {
    let interrupt = Interrupt::listen();
    assert!(!interrupt.is_set());
    let waiter = interrupt.clone();
    let task = tokio::spawn(async move { waiter.wait().await });
    interrupt.trigger();
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("in time")
        .expect("the task ends");
    assert!(interrupt.is_set());
}
