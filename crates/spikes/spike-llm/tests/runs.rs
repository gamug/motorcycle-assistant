//! The run against a local server: no test reaches the provider, needs a key or touches the
//! ledger of the repository.

mod server;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use ecta_core::{KeyName, KeyStore};
use ecta_progress::{Bars, Interrupt, OpenError, Run};
use serde_json::Value;
use server::{Reply, Server};
use spike_llm::Stop;
use spike_llm::chat::{Question, TEMPLATES, Templates};
use spike_llm::ledger::Ledger;
use spike_llm::run::{self, Config, check_url, identity, key_store, open_ledger};
use tempfile::{TempDir, tempdir};

const KEY: &str = "sk-invented-key-of-the-tests";
/// The planned calls of the built-in questions.
const UNITS: usize = 19;
const FIRST: &str = "q1-text-off-1";

struct Fixture {
    folder: TempDir,
    server: Server,
}

impl Fixture {
    fn new() -> Self {
        Self {
            folder: tempdir().expect("a folder"),
            server: Server::start(),
        }
    }

    fn data(&self) -> PathBuf {
        self.folder.path().join("data")
    }

    /// The command with the data folder and the address of the test server.
    fn command_to(&self, command: &str, url: &str) -> Command {
        assert!(url.starts_with("http://127.0.0.1:"), "tests stay local");
        let mut built = Command::new(env!("CARGO_BIN_EXE_spike-llm"));
        built
            .arg(command)
            .arg("--data")
            .arg(self.data())
            .args(["--url", url])
            .env("LLM_API_KEY", KEY)
            .env("NO_PROXY", "127.0.0.1");
        built
    }

    fn run(&self) -> Command {
        let mut built = self.command_to("run", &self.server.url());
        built.args(["--retry-wait-ms", "20", "--idle-timeout-ms", "3000"]);
        built
    }

    fn status(&self) -> String {
        succeed(&mut self.command_to("status", &self.server.url()))
    }

    fn unit(&self, run: u32, unit: &str) -> PathBuf {
        self.data()
            .join(format!("runs/run-{run:03}/units/{unit}.json"))
    }

    /// The bytes of every result file of a run, by name.
    fn results(&self, run: u32) -> BTreeMap<String, Vec<u8>> {
        let folder = self.data().join(format!("runs/run-{run:03}/units"));
        fs::read_dir(folder)
            .expect("results")
            .map(|entry| {
                let entry = entry.expect("an entry");
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    fs::read(entry.path()).expect("reads"),
                )
            })
            .collect()
    }

    fn result(&self, run: u32, unit: &str) -> Value {
        serde_json::from_slice(&fs::read(self.unit(run, unit)).expect("a result")).expect("JSON")
    }

    /// The calls in the ledger and their cost.
    fn ledger(&self) -> (usize, u64) {
        let ledger = Ledger::open(&self.data().join("ledger.json")).expect("opens");
        (ledger.calls(), ledger.spent())
    }

    fn asked(&self) -> usize {
        self.server.requests().len()
    }

    fn done_units(&self) -> Vec<String> {
        let state = fs::read(self.data().join("runs/run-001/state.json")).expect("a state");
        let state: Value = serde_json::from_slice(&state).expect("JSON");
        state["done"]
            .as_object()
            .expect("done")
            .keys()
            .cloned()
            .collect()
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
    assert_eq!(output.status.code(), Some(1), "{text}");
    text
}

fn interrupted(command: &mut Command) -> String {
    let output = command.output().expect("runs");
    let text = text(&output);
    assert_eq!(output.status.code(), Some(130), "{text}");
    text
}

fn assert_no_resume_hint(output: &str) {
    assert!(!output.contains("run the same command again"), "{output}");
    assert!(
        output.contains("running it again sends nothing more"),
        "{output}"
    );
}

fn all_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            all_files(&path, found);
        } else {
            found.push(path);
        }
    }
}

#[test]
fn every_unit_is_asked_once_within_the_rules_and_a_second_run_asks_nothing() {
    let fixture = Fixture::new();
    let first = succeed(&mut fixture.run());
    assert_eq!(fixture.asked(), UNITS, "{first}");
    assert_eq!(fixture.results(1).len(), UNITS);
    let (mut thinking, mut json) = (0, 0);
    for (head, body) in fixture.server.requests() {
        assert!(head.starts_with("POST /chat/completions "), "{head}");
        assert!(
            head.contains(&format!("authorization: Bearer {KEY}")),
            "{head}"
        );
        let body: Value = serde_json::from_str(&body).expect("JSON");
        assert_eq!(body["model"], "deepseek-flash");
        assert_eq!(body["stream"], true);
        assert_eq!(body["stream_options"]["include_usage"], true);
        assert!(
            body["max_tokens"]
                .as_u64()
                .is_some_and(|max| max > 0 && max <= 4000)
        );
        assert!(body.get("user_id").is_none() && body.get("user").is_none());
        match body["thinking"]["type"].as_str() {
            Some("enabled") => thinking += 1,
            Some("disabled") => {}
            other => panic!("thinking {other:?}"),
        }
        if body["response_format"]["type"] == "json_object" {
            json += 1;
            assert!(body["messages"].to_string().to_lowercase().contains("json"));
        }
    }
    assert_eq!((thinking, json), (9, 6));
    let second = succeed(&mut fixture.run());
    assert_eq!(fixture.asked(), UNITS, "{second}");
    assert!(fixture.status().contains("finished"));
    // The key reaches the provider and nothing else.
    assert!(!format!("{first}{second}").contains(KEY));
    let mut files = Vec::new();
    all_files(&fixture.data(), &mut files);
    for file in files {
        let content = String::from_utf8_lossy(&fs::read(&file).expect("reads")).into_owned();
        assert!(!content.contains(KEY), "{}", file.display());
    }
}

#[test]
fn the_cost_of_the_usage_replaces_the_worst_cost_and_a_cancelled_call_keeps_it() {
    let fixture = Fixture::new();
    fixture.server.cache_hits(20);
    succeed(&mut fixture.run());
    let (calls, spent) = fixture.ledger();
    assert_eq!(calls, UNITS);
    let cached = 20 * 6 + 80 * 300 + 40 * 1200;
    let cancelled = spent - (UNITS as u64 - 1) * cached;
    // The worst cost of the cancelled call, which has no usage.
    assert!(
        cancelled > 800 * 1200 && cancelled < 10_000_000,
        "{cancelled}"
    );
    let result = fixture.result(1, "q1-text-off-1");
    assert_eq!(result["outcome"], "answered");
    assert_eq!(result["usage"]["completion_tokens"], 40);
    assert_eq!(result["cost_nano_usd"], cached);
    assert_eq!(result["content"], "Se aprieta a 25 N·m, según el pasaje 1.");
    assert_eq!(
        fixture.result(1, "q1-text-on-1")["usage"]["reasoning_tokens"],
        10
    );
}

#[test]
fn a_cancelled_answer_is_dropped_after_its_first_text() {
    let fixture = Fixture::new();
    fixture.server.sound(UNITS - 1).then(Reply::Stall);
    let started = Instant::now();
    succeed(&mut fixture.run());
    assert!(started.elapsed() < Duration::from_secs(30));
    assert_eq!(
        fixture.asked(),
        UNITS,
        "a cancelled call is not asked again"
    );
    let result = fixture.result(1, "q1-cancel-off");
    assert_eq!(result["outcome"], "cancelled");
    assert!(result["content"].is_null() && result["usage"].is_null());
}

#[test]
fn blank_and_invalid_json_and_a_cut_off_answer_are_results_and_the_run_goes_on() {
    let fixture = Fixture::new();
    // The JSON units come after the twelve text units.
    fixture
        .server
        .then(Reply::Text("  "))
        .then(Reply::Finish("length"))
        .sound(10)
        .then(Reply::Text("    "))
        .then(Reply::Text("{\"answer\": \"a"))
        .then(Reply::Text("{\"passages\": [1]}"));
    succeed(&mut fixture.run());
    assert_eq!(fixture.asked(), UNITS);
    let outcome = |unit: &str| fixture.result(1, unit)["outcome"].clone();
    assert_eq!(outcome("q1-text-off-1"), "blank");
    assert_eq!(outcome("q1-text-on-1"), "cut_off");
    assert_eq!(outcome("q1-json-off"), "blank");
    assert_eq!(outcome("q1-json-on"), "invalid_json");
    assert_eq!(outcome("q2-json-off"), "wrong_shape");
    assert_eq!(outcome("q2-json-on"), "valid_json");
}

#[test]
fn a_rejected_key_or_no_balance_stops_at_once_without_retries() {
    for (status, code) in [
        (401, "llm.key_rejected"),
        (402, "llm.no_balance"),
        (400, "llm.http.400"),
    ] {
        let fixture = Fixture::new();
        fixture.server.always(Some(Reply::Status(status)));
        let output = refused(&mut fixture.run());
        assert!(output.contains(code), "{output}");
        assert!(
            output.contains(&format!("stopped while asking {FIRST}")),
            "{output}"
        );
        assert!(
            output.contains("run the same command again to resume"),
            "{output}"
        );
        assert_eq!(fixture.asked(), 1, "{status}");
        assert_eq!(fixture.ledger(), (1, 0), "a refused request costs nothing");
        let status = fixture.status();
        assert!(
            !status.contains(": finished") && status.contains(FIRST),
            "{status}"
        );
    }
}

#[test]
fn a_provider_that_stays_busy_is_asked_three_times_and_no_more() {
    for (status, code) in [
        (429, "llm.rate_limited"),
        (500, "llm.server"),
        (503, "llm.server"),
    ] {
        let fixture = Fixture::new();
        fixture.server.always(Some(Reply::Status(status)));
        let output = refused(&mut fixture.run());
        assert!(output.contains(code), "{output}");
        assert_eq!(fixture.asked(), 3, "{status}");
        let (calls, spent) = fixture.ledger();
        assert_eq!(calls, 3, "every attempt counts");
        // A request turned down costs nothing; after a server failure that is not known.
        assert_eq!(spent == 0, status == 429, "{status}: {spent}");
    }
}

#[test]
fn an_attempt_that_succeeds_after_a_busy_one_or_a_broken_stream_completes_the_unit() {
    for fault in [
        Reply::Status(429),
        Reply::Cut,
        Reply::Finish("insufficient_system_resource"),
    ] {
        let fixture = Fixture::new();
        fixture.server.then(fault.clone());
        succeed(&mut fixture.run());
        assert_eq!(fixture.asked(), UNITS + 1, "{fault:?}");
        assert_eq!(fixture.ledger().0, UNITS + 1);
        assert_eq!(fixture.result(1, FIRST)["outcome"], "answered");
    }
}

#[test]
fn a_stream_that_stops_early_every_time_fails_and_keeps_its_worst_cost() {
    let fixture = Fixture::new();
    fixture.server.always(Some(Reply::Cut));
    let output = refused(&mut fixture.run());
    assert!(output.contains("llm.stream.stopped_early"), "{output}");
    assert_eq!(fixture.asked(), 3);
    assert!(fixture.ledger().1 > 3 * 800 * 1200);
    assert!(!fixture.unit(1, FIRST).exists());
}

#[test]
fn no_connection_is_told_apart_from_a_rejected_key() {
    let fixture = Fixture::new();
    let closed = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listens");
        listener.local_addr().expect("an address")
    };
    let mut command = fixture.command_to("run", &format!("http://{closed}"));
    command.args(["--retry-wait-ms", "20"]);
    let output = refused(&mut command);
    assert!(output.contains("llm.offline"), "{output}");
    assert!(!output.contains("key_rejected"), "{output}");
    assert_eq!(fixture.ledger(), (3, 0), "nothing was sent");
}

#[test]
fn a_provider_that_says_nothing_or_never_ends_is_timed_out() {
    for (reply, extra) in [
        (Reply::Silent, ["--idle-timeout-ms", "300"]),
        (Reply::Stall, ["--idle-timeout-ms", "300"]),
        // Keep-alives hold off the idle limit: the limit on the whole call ends it.
        (Reply::KeepAlive, ["--total-timeout-ms", "1500"]),
    ] {
        let fixture = Fixture::new();
        fixture.server.always(Some(reply.clone()));
        let started = Instant::now();
        let output = refused(fixture.run().args(extra));
        assert!(output.contains("llm.timed_out"), "{reply:?}: {output}");
        assert!(started.elapsed() < Duration::from_secs(30), "{reply:?}");
        assert!(fixture.asked() <= 3 && fixture.asked() >= 1, "{reply:?}");
    }
}

#[test]
fn an_interruption_in_each_long_step_names_it_and_the_next_run_finishes() {
    // Waiting for the answer, reading it, and waiting before a retry.
    for reply in [Reply::Silent, Reply::Stall, Reply::Status(429)] {
        let fixture = Fixture::new();
        fixture.server.sound(2).then(reply.clone());
        let mut command = fixture.command_to("run", &fixture.server.url());
        command.args(["--retry-wait-ms", "60000", "--interrupt-after-ms", "2000"]);
        let started = Instant::now();
        let output = interrupted(&mut command);
        assert!(started.elapsed() < Duration::from_secs(30), "{reply:?}");
        assert!(
            output.contains("interrupted: stopped while asking q2-text-off-1; run the same command again to resume"),
            "{reply:?}: {output}"
        );
        assert!(fixture.status().contains("stopped before the end"));
        // The interrupted call counts, at its worst cost unless the provider refused it.
        assert_eq!(fixture.ledger().0, 3);
        succeed(&mut fixture.run());
        assert_eq!(fixture.asked(), UNITS + 1, "{reply:?}");
        assert_eq!(fixture.ledger().0, UNITS + 1);
    }
}

#[test]
fn a_stopped_and_a_resumed_run_write_the_same_files_as_an_uninterrupted_one() {
    let whole = Fixture::new();
    succeed(&mut whole.run());
    let stopped = Fixture::new();
    stopped.server.sound(5).then(Reply::Status(401));
    refused(&mut stopped.run());
    assert_eq!(stopped.results(1).len(), 5);
    stopped.server.sound(8).then(Reply::Stall);
    interrupted(
        stopped
            .run()
            .args(["--interrupt-after-ms", "2000", "--idle-timeout-ms", "60000"]),
    );
    succeed(&mut stopped.run());
    assert_eq!(stopped.asked(), UNITS + 2, "no finished call is repeated");
    assert_eq!(whole.results(1), stopped.results(1));
}

#[test]
fn another_working_folder_and_other_line_endings_give_the_same_files() {
    let whole = Fixture::new();
    succeed(&mut whole.run());
    let other = Fixture::new();
    other.server.use_crlf();
    let built_in = include_str!("../src/questions.json").replace("\r\n", "\n");
    let questions = other.folder.path().join("questions.json");
    fs::write(&questions, built_in.replace('\n', "\r\n")).expect("writes");
    succeed(
        other
            .run()
            .arg("--questions")
            .arg(&questions)
            .current_dir(other.folder.path()),
    );
    assert_eq!(whole.results(1), other.results(1));
}

#[test]
fn changed_inputs_or_settings_are_refused_before_anything_is_sent() {
    let fixture = Fixture::new();
    fixture.server.sound(2).then(Reply::Status(401));
    refused(&mut fixture.run());
    let output = refused(fixture.run().args(["--model", "another-model"]));
    assert!(output.contains("different setting model"), "{output}");
    let other = Server::start();
    let mut command = fixture.command_to("run", &other.url());
    let output = refused(&mut command);
    assert!(output.contains("different setting url"), "{output}");
    let changed = include_str!("../src/questions.json").replace("Brumar", "Zarpa");
    let questions = fixture.folder.path().join("questions.json");
    fs::write(&questions, changed).expect("writes");
    let output = refused(fixture.run().arg("--questions").arg(&questions));
    assert!(output.contains("different input"), "{output}");
    assert_eq!((fixture.asked(), other.requests().len()), (3, 0));
}

#[test]
fn a_restart_keeps_the_call_count_and_continues_its_own_unfinished_run() {
    let fixture = Fixture::new();
    succeed(&mut fixture.run());
    let output = refused(fixture.run().arg("--restart"));
    assert!(output.contains("30 calls"), "{output}");
    assert_no_resume_hint(&output);
    assert_eq!((fixture.asked(), fixture.ledger().0), (30, 30));
    assert_eq!(fixture.results(2).len(), 30 - UNITS);
    let output = refused(fixture.run().arg("--restart"));
    assert!(output.contains("continuing run-002"), "{output}");
    // New settings do not give calls back either.
    let output = refused(
        fixture
            .run()
            .args(["--restart", "--model", "another-model"]),
    );
    assert!(output.contains("30 calls"), "{output}");
    assert_eq!((fixture.asked(), fixture.ledger().0), (30, 30));
}

#[test]
fn a_call_that_could_pass_one_dollar_is_not_sent() {
    let fixture = Fixture::new();
    let mut ledger = Ledger::open(&fixture.data().join("ledger.json")).expect("opens");
    ledger.reserve("earlier", 999_999_000).expect("room");
    drop(ledger);
    let output = refused(&mut fixture.run());
    assert!(output.contains("1 USD"), "{output}");
    assert_no_resume_hint(&output);
    assert_eq!(fixture.asked(), 0);
}

#[test]
fn a_call_that_cannot_be_recorded_is_not_sent() {
    let fixture = Fixture::new();
    fs::create_dir_all(fixture.data().join("ledger.json.tmp")).expect("in the way");
    let output = refused(&mut fixture.run());
    assert!(output.contains("ledger"), "{output}");
    assert_eq!(fixture.asked(), 0);
}

#[test]
fn a_damaged_or_missing_ledger_stops_the_run() {
    let fixture = Fixture::new();
    fixture.server.sound(1).then(Reply::Status(401));
    refused(&mut fixture.run());
    let path = fixture.data().join("ledger.json");
    let saved = fs::read(&path).expect("there");
    fs::write(&path, "damaged").expect("writes");
    let output = refused(&mut fixture.run());
    assert!(output.contains("ledger is damaged"), "{output}");
    assert_eq!(fs::read(&path).expect("there"), b"damaged");
    fs::remove_file(&path).expect("removes");
    let output = refused(&mut fixture.run());
    assert!(output.contains("ledger is missing"), "{output}");
    assert_eq!(fixture.asked(), 2);
    fs::write(&path, saved).expect("writes");
    succeed(&mut fixture.run());
}

#[test]
fn two_runs_cannot_share_a_ledger() {
    let fixture = Fixture::new();
    let held = Ledger::open(&fixture.data().join("ledger.json")).expect("opens");
    let output = refused(&mut fixture.run());
    assert!(output.contains("another run"), "{output}");
    assert_eq!(fixture.asked(), 0);
    drop(held);
}

#[test]
fn a_lost_or_damaged_result_is_asked_again_and_the_status_does_not_say_finished() {
    let fixture = Fixture::new();
    succeed(&mut fixture.run());
    let before = fixture.results(1);
    fs::remove_file(fixture.unit(1, FIRST)).expect("removes");
    let changed = fs::read_to_string(fixture.unit(1, "q1-json-off"))
        .expect("reads")
        .replace("25", "99");
    fs::write(fixture.unit(1, "q1-json-off"), changed).expect("writes");
    let status = fixture.status();
    // Our own words: nothing here depends on how the progress library words its status.
    let expected = "run 1: 2 result files are lost or damaged; run the same command again to \
                    resume\ndone: 17 of 19\n";
    assert!(status.starts_with(expected), "{status}");
    succeed(&mut fixture.run());
    assert_eq!(fixture.asked(), UNITS + 2);
    assert_eq!(fixture.results(1), before);
    assert!(fixture.status().contains(": finished"));
}

#[test]
fn a_unit_is_done_only_once_its_result_is_saved_whole() {
    let fixture = Fixture::new();
    fixture.server.sound(1).then(Reply::Status(401));
    refused(&mut fixture.run());
    // The temporary file of the atomic write cannot be made: a write in place would succeed.
    let blocked = fixture.unit(1, "q1-text-on-1").with_extension("json.tmp");
    fs::create_dir(&blocked).expect("in the way");
    let output = refused(&mut fixture.run());
    assert!(
        output.contains("stopped while saving q1-text-on-1"),
        "{output}"
    );
    assert_eq!(fixture.done_units(), [FIRST]);
    assert!(!fixture.unit(1, "q1-text-on-1").exists());
    fs::remove_dir(&blocked).expect("removes");
    succeed(&mut fixture.run());
    assert_eq!(fixture.asked(), UNITS + 2);
}

#[test]
fn a_saved_result_that_was_not_marked_done_is_not_asked_again() {
    let fixture = Fixture::new();
    succeed(&mut fixture.run());
    let path = fixture.data().join("runs/run-001/state.json");
    let mut state: Value = serde_json::from_slice(&fs::read(&path).expect("reads")).expect("JSON");
    state["done"].as_object_mut().expect("done").remove(FIRST);
    state["finished"] = false.into();
    fs::write(&path, state.to_string()).expect("writes");
    succeed(&mut fixture.run());
    assert_eq!(fixture.asked(), UNITS);
    assert_eq!(fixture.done_units().len(), UNITS);
}

#[test]
fn progress_is_shown_as_lines_or_as_a_bar() {
    let fixture = Fixture::new();
    let output = succeed(fixture.run().arg("--no-bars"));
    assert!(output.contains("progress: 0/19 done"), "{output}");
    assert!(output.contains("progress: 19/19 done"), "{output}");
    assert!(!output.contains('\x1b'), "{output}");
    let fixture = Fixture::new();
    let output = succeed(fixture.run().arg("--bars"));
    assert!(
        output.contains('\x1b') && output.contains("19/19 done"),
        "{output}"
    );
    // While one call takes long, lines still come.
    let fixture = Fixture::new();
    fixture.server.always(Some(Reply::Silent));
    let output = refused(fixture.run().args([
        "--no-bars",
        "--idle-timeout-ms",
        "600",
        "--progress-interval-ms",
        "100",
    ]));
    assert!(output.matches("now q1-text-off-1").count() > 3, "{output}");
}

#[test]
fn the_summary_gives_the_times_of_each_unit() {
    let fixture = Fixture::new();
    let output = succeed(&mut fixture.run());
    let line = output
        .lines()
        .find(|line| line.starts_with("q1-text-on-1 "))
        .expect("a line for the unit");
    for part in [
        "answered",
        "first_reasoning_ms=",
        "first_text_ms=",
        "total_ms=",
    ] {
        assert!(line.contains(part), "{line}");
    }
    assert!(output.contains("calls: 19 of 30"), "{output}");
    assert!(fixture.status().contains("calls: 19 of 30"));
}

#[test]
fn without_a_key_nothing_is_sent() {
    let fixture = Fixture::new();
    let output = refused(fixture.run().env_remove("LLM_API_KEY"));
    assert!(output.contains("LLM_API_KEY"), "{output}");
    assert_eq!(fixture.asked(), 0);
}

#[test]
fn a_test_server_never_gets_the_key_of_the_env_file() {
    let folder = tempdir().expect("a folder");
    let file = folder.path().join(".env");
    fs::write(&file, "LLM_API_KEY=sk-invented-in-a-file\n").expect("writes");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    let found = |url: &str| {
        let store = key_store(url, &file, |_| None);
        runtime.block_on(store.get(KeyName::Llm)).expect("readable")
    };
    assert!(found("http://127.0.0.1:9").is_none());
    assert!(found("https://api.deepseek.com").is_some());
}

#[test]
fn the_key_is_sent_only_to_the_provider_or_to_this_computer() {
    for url in ["https://api.deepseek.com", "http://127.0.0.1:9"] {
        assert!(check_url(url).is_ok(), "{url}");
    }
    for url in [
        "https://example.invalid",
        "https://api.deepseek.com.example.invalid",
        "http://api.deepseek.com",
        "https://api.deepseek.com:8443",
        "http://127.0.0.1:9@example.invalid",
        "http://localhost:9.example.invalid",
    ] {
        assert!(check_url(url).is_err(), "{url}");
    }
}

#[test]
fn a_resume_after_a_changed_template_or_token_limit_is_refused() {
    let questions: Vec<Question> =
        serde_json::from_str(include_str!("../src/questions.json")).expect("questions");
    let made =
        |templates: &Templates| identity("http://127.0.0.1:9", "a-model", &questions, templates);
    let changes = [
        Templates {
            system: "Another prompt.",
            ..TEMPLATES
        },
        Templates {
            json: " Another json instruction.",
            ..TEMPLATES
        },
        Templates {
            max_tokens: TEMPLATES.max_tokens + 1,
            ..TEMPLATES
        },
        Templates {
            max_tokens_thinking: TEMPLATES.max_tokens_thinking + 1,
            ..TEMPLATES
        },
        // The two limits swapped leave the largest as it was.
        Templates {
            max_tokens: TEMPLATES.max_tokens_thinking,
            max_tokens_thinking: TEMPLATES.max_tokens,
            ..TEMPLATES
        },
    ];
    for templates in changes {
        let folder = tempdir().expect("a folder");
        drop(Run::open(folder.path(), made(&TEMPLATES), false).expect("begins"));
        drop(Run::open(folder.path(), made(&TEMPLATES), false).expect("resumes"));
        let resumed = Run::open(folder.path(), made(&templates), false);
        assert!(
            matches!(resumed, Err(OpenError::Changed(_))),
            "{templates:?}"
        );
    }
}

#[test]
fn the_saved_state_records_the_request_templates_and_each_limit() {
    let fixture = Fixture::new();
    succeed(&mut fixture.run());
    let state = fs::read(fixture.data().join("runs/run-001/state.json")).expect("a state");
    let state: Value = serde_json::from_slice(&state).expect("JSON");
    let settings = &state["identity"]["settings"];
    assert_eq!(settings["max_tokens"], "800");
    assert_eq!(settings["max_tokens_thinking"], "4000");
    let templates = &state["identity"]["versions"]["request_templates"];
    assert_eq!(templates.as_str().map(str::len), Some(64), "{state}");
}

/// Only the ledger is opened, in an invented repository: nothing is asked of the provider.
#[test]
fn another_data_folder_does_not_reset_the_ledger_of_the_provider() {
    let provider = "https://api.deepseek.com";
    let repository = tempdir().expect("a folder");
    let (first, second) = (repository.path().join("a"), repository.path().join("b"));
    let open = |data: &Path| open_ledger(provider, data, repository.path());
    let ledger = repository.path().join("data/spike-llm/ledger.json");
    open(&first).expect("opens").reserve("u", 5).expect("room");
    fs::remove_file(&ledger).expect("removes");
    match open(&second) {
        Err(Stop::Failed(why)) => assert!(why.contains("ledger is missing"), "{why}"),
        _ => panic!("a removed ledger was started again"),
    }
}

/// A ledger from before it left a mark: the results in its own folder stand for it.
#[test]
fn results_in_the_folder_of_the_provider_ledger_count_whatever_the_data_folder() {
    let repository = tempdir().expect("a folder");
    let units = repository.path().join("data/spike-llm/runs/run-001/units");
    fs::create_dir_all(&units).expect("folders");
    fs::write(units.join("u.json"), "{}").expect("writes");
    let elsewhere = repository.path().join("elsewhere");
    let opened = open_ledger("https://api.deepseek.com", &elsewhere, repository.path());
    assert!(opened.is_err());
}

/// The address is refused by the run itself, before the key or the ledger. Only the library is
/// called, in an invented repository, and the host cannot resolve: a broken check sends nothing
/// and writes nothing real.
#[test]
fn a_run_to_another_address_stops_before_the_key_and_the_ledger() {
    let repository = tempdir().expect("a folder");
    let env = "LLM_API_KEY=sk-invented-in-a-file\n";
    fs::write(repository.path().join(".env"), env).expect("writes");
    let config = Config {
        url: "https://nowhere.invalid".to_owned(),
        model: "a-model".to_owned(),
        questions: None,
        data: repository.path().join("elsewhere"),
        repository: repository.path().to_owned(),
        restart: false,
        bars: Bars::Off,
        idle_timeout: Duration::from_secs(3),
        total_timeout: Duration::from_secs(10),
        retry_wait: Duration::from_millis(20),
        progress_interval: Duration::from_secs(5),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let ended = runtime.block_on(async { run::run(&config, &Interrupt::listen()).await });
    match ended {
        Err(Stop::Failed(why)) => assert!(why.starts_with("the address must be"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(!repository.path().join("data").exists(), "no ledger");
    assert!(!config.data.exists(), "no run");
}

#[test]
fn a_redirect_is_not_followed() {
    let fixture = Fixture::new();
    let other = Server::start();
    let to = format!("{}/chat/completions", other.url());
    fixture.server.always(Some(Reply::Redirect(to)));
    let output = refused(&mut fixture.run());
    assert!(output.contains("llm.http.307"), "{output}");
    assert_eq!((fixture.asked(), other.requests().len()), (1, 0));
}

#[test]
fn a_test_server_is_asked_directly_whatever_proxy_is_set() {
    let fixture = Fixture::new();
    let proxy = Server::start();
    let mut command = fixture.run();
    command
        .env_remove("NO_PROXY")
        .env_remove("ALL_PROXY")
        .env("HTTP_PROXY", proxy.url());
    succeed(&mut command);
    assert_eq!((fixture.asked(), proxy.requests().len()), (UNITS, 0));
}

/// The ledger's own folder is empty here: only the results under the data folder say that there
/// was one. Only the ledger is opened, in an invented repository.
#[test]
fn results_under_the_data_folder_refuse_a_missing_ledger_of_the_provider() {
    let repository = tempdir().expect("a folder");
    let data = repository.path().join("elsewhere");
    fs::create_dir_all(data.join("runs/run-001/units")).expect("folders");
    fs::write(data.join("runs/run-001/units/u.json"), "{}").expect("writes");
    let opened = open_ledger("https://api.deepseek.com", &data, repository.path());
    match opened {
        Err(Stop::Failed(why)) => assert!(why.contains("ledger is missing"), "{why}"),
        _ => panic!("the count was started again"),
    }
    assert!(
        !repository
            .path()
            .join("data/spike-llm/ledger.json")
            .exists()
    );
}

#[test]
fn an_interruption_between_units_starts_and_sends_nothing_more() {
    let fixture = Fixture::new();
    let output = interrupted(fixture.run().args(["--interrupt-after-ms", "0"]));
    assert!(
        output.contains(&format!("stopped while asking {FIRST}")),
        "{output}"
    );
    assert_eq!((fixture.asked(), fixture.ledger().0), (0, 0));
    let state = fs::read(fixture.data().join("runs/run-001/state.json")).expect("a state");
    let state: Value = serde_json::from_slice(&state).expect("JSON");
    assert!(state["running"].is_null(), "a unit was started: {state}");
}
