//! What a call logs. Every test runs on one thread, on tokio's paused clock.

use std::cell::RefCell;
use std::future::{pending, ready};
use std::io;
use std::sync::Once;
use std::time::Duration;

use ecta_resilience::{Error, Failure, Policy, Resilient, Verdict, log_refusal};
use tokio::time::{advance, sleep};

thread_local! {
    static LOG: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Writes each event to the buffer of the thread that made it, so tests do not mix.
struct PerThread;

impl io::Write for PerThread {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOG.with_borrow_mut(|log| log.extend_from_slice(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn capture() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        tracing_subscriber::fmt()
            .with_writer(|| PerThread)
            .with_max_level(tracing::Level::TRACE)
            .with_target(false)
            .without_time()
            .with_ansi(false)
            .init();
    });
}

/// The lines logged by this thread since the last time.
fn logged() -> Vec<String> {
    let bytes = LOG.take();
    let text = String::from_utf8(bytes).expect("UTF-8");
    text.lines()
        .map(|line| line.trim_start().to_owned())
        .collect()
}

/// The value of one field of a line.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.split(' ')
        .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
}

fn resilient() -> Resilient {
    capture();
    Resilient::new(Policy {
        total_timeout: Duration::from_secs(10),
        max_attempts: 3,
        first_wait: Duration::from_millis(100),
        breaker_threshold: 2,
        breaker_open: Duration::from_secs(30),
    })
}

/// An error that must never reach a log, whatever it says.
struct Secret(Failure);

impl std::fmt::Display for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("zebrawood")
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("zebrawood")
    }
}

fn verdict(error: &Secret) -> Verdict {
    Verdict {
        code: "storage.busy",
        result_code: Some(5),
        ..Verdict::from(error.0)
    }
}

async fn call(resilient: &Resilient, failure: Option<Failure>) -> Result<(), Error<Secret>> {
    resilient
        .run("test.read", verdict, || {
            ready(failure.map_or(Ok(()), |failure| Err(Secret(failure))))
        })
        .await
}

#[tokio::test(start_paused = true)]
async fn a_success_logs_nothing() {
    let resilient = resilient();
    assert!(call(&resilient, None).await.is_ok());
    assert_eq!(logged(), [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn each_retry_warns_and_the_final_failure_is_an_error() {
    let resilient = resilient();
    assert!(call(&resilient, Some(Failure::Busy)).await.is_err());

    let lines = logged();
    assert_eq!(lines.len(), 3, "{lines:?}");
    for (line, (level, attempt, elapsed)) in lines.iter().zip([
        ("WARN", "1", "0"),
        ("WARN", "2", "100"),
        ("ERROR", "3", "300"),
    ]) {
        assert!(line.starts_with(level), "{line}");
        assert_eq!(field(line, "operation"), Some("\"test.read\""), "{line}");
        assert_eq!(field(line, "code"), Some("\"storage.busy\""), "{line}");
        assert_eq!(field(line, "result_code"), Some("5"), "{line}");
        assert_eq!(field(line, "attempt"), Some(attempt), "{line}");
        assert_eq!(field(line, "elapsed_ms"), Some(elapsed), "{line}");
        assert!(!line.contains("zebrawood"), "{line}");
    }
    // One number for the whole operation, and another for the next one.
    let number = field(&lines[0], "operation_number").expect("a number");
    assert!(
        lines
            .iter()
            .all(|line| field(line, "operation_number") == Some(number))
    );
    assert!(call(&resilient, Some(Failure::Refused)).await.is_err());
    let next = logged();
    assert_eq!(next.len(), 1, "{next:?}");
    assert!(next[0].starts_with("ERROR"), "{next:?}");
    assert_ne!(field(&next[0], "operation_number"), Some(number));
}

#[tokio::test(start_paused = true)]
async fn a_timeout_is_an_error_without_a_result_code() {
    let resilient = resilient();
    let result: Result<(), Error<Secret>> = resilient.run("test.read", verdict, pending).await;
    assert!(result.is_err());
    let lines = logged();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("ERROR"), "{lines:?}");
    assert_eq!(field(&lines[0], "code"), Some("\"resilience.timed_out\""));
    assert_eq!(field(&lines[0], "result_code"), None);
    assert_eq!(field(&lines[0], "elapsed_ms"), Some("10000"));
}

#[tokio::test(start_paused = true)]
async fn the_breaker_logs_when_it_opens_refuses_and_closes() {
    let resilient = resilient();
    for _ in 0..2 {
        assert!(call(&resilient, Some(Failure::Unavailable)).await.is_err());
    }
    let lines = logged();
    let opened: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("circuit breaker opened"))
        .collect();
    assert_eq!(opened.len(), 1, "{lines:?}");
    assert!(opened[0].starts_with("WARN"), "{lines:?}");
    assert_eq!(field(opened[0], "operation"), Some("\"test.read\""));

    assert!(call(&resilient, None).await.is_err());
    let lines = logged();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        field(&lines[0], "code"),
        Some("\"resilience.breaker_open\"")
    );
    assert_eq!(field(&lines[0], "attempt"), Some("0"));

    advance(Duration::from_secs(30)).await;
    assert!(call(&resilient, None).await.is_ok());
    let lines = logged();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("INFO"), "{lines:?}");
    assert!(lines[0].contains("circuit breaker closed"), "{lines:?}");
    sleep(Duration::ZERO).await;
}

#[tokio::test(start_paused = true)]
async fn a_refusal_before_any_call_is_an_error() {
    capture();
    log_refusal("test.write", "storage.invalid_input");
    let lines = logged();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("ERROR"), "{lines:?}");
    assert_eq!(field(&lines[0], "operation"), Some("\"test.write\""));
    assert_eq!(field(&lines[0], "code"), Some("\"storage.invalid_input\""));
    assert!(field(&lines[0], "operation_number").is_some());
}
