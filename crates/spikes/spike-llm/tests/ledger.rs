//! The ledger that holds the limit of calls and cost, in temporary folders only.

use std::fs;
use std::path::Path;

use spike_llm::ledger::{self, Ledger, MAX_CALLS, MAX_NANO_USD, Refusal};
use tempfile::tempdir;

#[test]
fn an_attempt_is_on_disk_with_its_worst_cost_before_it_is_settled() {
    let folder = tempdir().expect("a folder");
    let path = folder.path().join("ledger.json");
    let mut ledger = Ledger::open(&path).expect("opens");
    ledger.reserve("u1", 500).expect("room");
    let saved = fs::read_to_string(&path).expect("saved before anything is sent");
    assert!(saved.contains("500") && saved.contains("u1"), "{saved}");
    drop(ledger);
    // Never settled, as after an interruption: it counts, at its worst cost.
    let ledger = Ledger::open(&path).expect("opens");
    assert_eq!((ledger.calls(), ledger.spent()), (1, 500));
}

#[test]
fn the_real_cost_replaces_the_worst_one() {
    let folder = tempdir().expect("a folder");
    let path = folder.path().join("ledger.json");
    let mut ledger = Ledger::open(&path).expect("opens");
    let entry = ledger.reserve("u1", 500).expect("room");
    ledger.settle(entry, 70).expect("saves");
    drop(ledger);
    let ledger = Ledger::open(&path).expect("opens");
    assert_eq!((ledger.calls(), ledger.spent()), (1, 70));
}

#[test]
fn the_call_after_the_last_one_allowed_is_refused() {
    let folder = tempdir().expect("a folder");
    let mut ledger = Ledger::open(&folder.path().join("ledger.json")).expect("opens");
    assert_eq!(MAX_CALLS, 30);
    for _ in 0..MAX_CALLS {
        ledger.reserve("u", 1).expect("room");
    }
    assert!(matches!(ledger.reserve("u", 1), Err(Refusal::Calls)));
    assert_eq!(ledger.calls(), MAX_CALLS);
}

#[test]
fn an_attempt_that_could_pass_the_cost_limit_is_refused() {
    let folder = tempdir().expect("a folder");
    let mut ledger = Ledger::open(&folder.path().join("ledger.json")).expect("opens");
    assert_eq!(MAX_NANO_USD, 1_000_000_000);
    ledger.reserve("u", MAX_NANO_USD - 10).expect("room");
    assert!(matches!(ledger.reserve("u", 11), Err(Refusal::Cost)));
    ledger.reserve("u", 10).expect("exactly the limit");
}

#[test]
fn a_second_run_cannot_open_a_ledger_in_use() {
    let folder = tempdir().expect("a folder");
    let path = folder.path().join("ledger.json");
    let held = Ledger::open(&path).expect("opens");
    assert!(matches!(Ledger::open(&path), Err(Refusal::Busy)));
    drop(held);
    Ledger::open(&path).expect("free again");
}

#[test]
fn a_damaged_ledger_is_refused_and_left_as_it_is() {
    let folder = tempdir().expect("a folder");
    let path = folder.path().join("ledger.json");
    fs::write(&path, "{ not a ledger").expect("writes");
    assert!(matches!(Ledger::open(&path), Err(Refusal::Damaged)));
    assert_eq!(fs::read_to_string(&path).expect("there"), "{ not a ledger");
}

#[test]
fn an_attempt_that_cannot_be_saved_is_refused_and_not_counted() {
    let folder = tempdir().expect("a folder");
    let path = folder.path().join("ledger.json");
    let mut ledger = Ledger::open(&path).expect("opens");
    ledger.reserve("u1", 5).expect("room");
    let saved = fs::read(&path).expect("there");
    // The temporary file of the atomic write cannot be made: a write in place would succeed.
    fs::create_dir(folder.path().join("ledger.json.tmp")).expect("a folder in the way");
    assert!(matches!(ledger.reserve("u2", 5), Err(Refusal::Write)));
    assert_eq!(ledger.calls(), 1);
    assert_eq!(fs::read(&path).expect("there"), saved);
}

#[test]
fn the_ledger_of_the_provider_is_in_the_repository_whatever_the_data_folder() {
    let (data, repository) = (Path::new("elsewhere"), Path::new("repo"));
    assert_eq!(
        ledger::path("https://api.deepseek.com", data, repository),
        repository.join("data/spike-llm/ledger.json")
    );
    // A local test server never counts against it.
    for url in ["http://127.0.0.1:9", "http://localhost:9"] {
        assert_eq!(
            ledger::path(url, data, repository),
            data.join("ledger.json"),
            "{url}"
        );
    }
}

#[test]
fn a_ledger_removed_after_use_is_not_started_again() {
    let folder = tempdir().expect("a folder");
    let path = folder.path().join("ledger.json");
    Ledger::open(&path)
        .expect("opens")
        .reserve("u", 5)
        .expect("room");
    fs::remove_file(&path).expect("removes");
    assert!(matches!(Ledger::open(&path), Err(Refusal::Missing)));
    assert_eq!(ledger::totals(&path), None, "not shown as no calls at all");
    assert!(!path.exists());
}

#[test]
fn results_beside_a_missing_ledger_refuse_it() {
    let folder = tempdir().expect("a folder");
    let units = folder.path().join("runs/run-001/units");
    fs::create_dir_all(&units).expect("folders");
    fs::write(units.join("u.json"), "{}").expect("writes");
    let path = folder.path().join("ledger.json");
    assert!(matches!(Ledger::open(&path), Err(Refusal::Missing)));
}
