//! Runs a call to something outside the program with a time limit, bounded retries with growing
//! waits, and a circuit breaker. Every adapter that makes such a call uses it.
//!
//! It logs a warning for each retry, an error for each operation that ends without a result, and
//! the opening and closing of the breaker (`adr-016`). An error is never written, only what its
//! [`Verdict`] says.

use std::future::{Future, ready};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tokio::time::{Instant, sleep, timeout_at};

/// The limits of one kind of call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// The limit of one operation, over all its attempts and the waits between them.
    pub total_timeout: Duration,
    pub max_attempts: u32,
    /// The wait before the second attempt. Each later wait is twice the one before.
    pub first_wait: Duration,
    /// How many operations in a row must fail for unavailability to open the breaker.
    pub breaker_threshold: u32,
    /// How long an open breaker refuses every call before it lets one try.
    pub breaker_open: Duration,
}

/// What an error says about the thing that was called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Busy for the moment: worth another attempt, and unavailable if the last one still finds it.
    Busy,
    /// It cannot serve calls, and another attempt would not help.
    Unavailable,
    /// It answered and refused this operation.
    Refused,
}

/// What a classifier says about an error. Nothing in it can carry text of the input: a log gets
/// these, never the error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub failure: Failure,
    /// A stable name of the error, such as `storage.busy`.
    pub code: &'static str,
    /// The result code of what was called, such as SQLite's, if it gave one.
    pub result_code: Option<u32>,
}

impl From<Failure> for Verdict {
    fn from(failure: Failure) -> Self {
        let code = match failure {
            Failure::Busy => "busy",
            Failure::Unavailable => "unavailable",
            Failure::Refused => "refused",
        };
        Self {
            failure,
            code,
            result_code: None,
        }
    }
}

/// Logs an operation that was refused before anything was called.
pub fn log_refusal(operation: &'static str, code: &'static str) {
    Call::new(operation).failed(code, None, 0);
}

/// Tells the operations of one run of the program apart in its log.
static OPERATIONS: AtomicU64 = AtomicU64::new(1);

/// What every event of one operation says about it.
struct Call {
    operation: &'static str,
    number: u64,
    started: Instant,
}

impl Call {
    fn new(operation: &'static str) -> Self {
        Self {
            operation,
            number: OPERATIONS.fetch_add(1, Ordering::Relaxed),
            started: Instant::now(),
        }
    }

    fn elapsed_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn retrying(&self, verdict: Verdict, attempt: u32) {
        tracing::warn!(
            operation = self.operation,
            code = verdict.code,
            result_code = verdict.result_code,
            attempt,
            elapsed_ms = self.elapsed_ms(),
            operation_number = self.number,
            "retrying"
        );
    }

    fn failed(&self, code: &'static str, result_code: Option<u32>, attempt: u32) {
        tracing::error!(
            operation = self.operation,
            code,
            result_code,
            attempt,
            elapsed_ms = self.elapsed_ms(),
            operation_number = self.number,
            "operation failed"
        );
    }

    fn breaker(&self, change: Change) {
        let (operation, operation_number) = (self.operation, self.number);
        match change {
            Change::Opened => {
                tracing::warn!(operation, operation_number, "circuit breaker opened");
            }
            Change::Closed => {
                tracing::info!(operation, operation_number, "circuit breaker closed");
            }
        }
    }
}

/// What the end of an operation did to the breaker.
#[derive(Clone, Copy)]
enum Change {
    Opened,
    Closed,
}

/// Why a call gave no result.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// The breaker is open, so nothing was called.
    Open,
    TimedOut,
    Failed(E),
}

/// A policy and the breaker of one thing that is called.
#[derive(Debug)]
pub struct Resilient {
    policy: Policy,
    breaker: Mutex<Breaker>,
}

#[derive(Debug, Default)]
struct Breaker {
    /// Operations in a row that found the thing unavailable.
    failures: u32,
    /// Set while the breaker is open: until then every call is refused.
    open_until: Option<Instant>,
    trial_running: bool,
}

/// The place of an operation that was let through. A trial gives its place back when dropped,
/// so that a cancelled one does not keep the breaker open for good.
struct Admission<'a> {
    resilient: &'a Resilient,
    trial: bool,
}

impl Drop for Admission<'_> {
    fn drop(&mut self) {
        if self.trial {
            self.resilient.breaker().trial_running = false;
        }
    }
}

impl Resilient {
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            breaker: Mutex::new(Breaker::default()),
        }
    }

    /// Runs the operation, again from its start after a busy failure.
    pub async fn run<T, E, V: Into<Verdict>, Fut>(
        &self,
        name: &'static str,
        classify: impl Fn(&E) -> V,
        operation: impl FnMut() -> Fut,
    ) -> Result<T, Error<E>>
    where
        Fut: Future<Output = Result<T, E>>,
    {
        self.run_then(name, classify, operation, |value| ready(Ok(value)))
            .await
    }

    /// Like [`Resilient::run`], for an operation that ends in a step that must not be cut off,
    /// such as a commit: a time limit there would not say whether it happened. That step needs a
    /// limit of its own.
    pub async fn run_then<P, T, E, V: Into<Verdict>, Prepare, Finish>(
        &self,
        name: &'static str,
        classify: impl Fn(&E) -> V,
        mut prepare: impl FnMut() -> Prepare,
        mut finish: impl FnMut(P) -> Finish,
    ) -> Result<T, Error<E>>
    where
        Prepare: Future<Output = Result<P, E>>,
        Finish: Future<Output = Result<T, E>>,
    {
        let call = Call::new(name);
        let Some(admission) = self.admit() else {
            call.failed("resilience.breaker_open", None, 0);
            return Err(Error::Open);
        };
        let deadline = call.started + self.policy.total_timeout;
        let mut wait = self.policy.first_wait;
        let mut attempt = 1;
        let (result, unavailable) = loop {
            let error = match timeout_at(deadline, prepare()).await {
                Err(_) => {
                    call.failed("resilience.timed_out", None, attempt);
                    break (Err(Error::TimedOut), true);
                }
                Ok(Err(error)) => error,
                Ok(Ok(prepared)) => match finish(prepared).await {
                    Ok(value) => break (Ok(value), false),
                    Err(error) => error,
                },
            };
            let verdict: Verdict = classify(&error).into();
            let again = verdict.failure == Failure::Busy
                && attempt < self.policy.max_attempts
                && Instant::now() + wait < deadline;
            if !again {
                call.failed(verdict.code, verdict.result_code, attempt);
                let unavailable = verdict.failure != Failure::Refused;
                break (Err(Error::Failed(error)), unavailable);
            }
            call.retrying(verdict, attempt);
            sleep(wait).await;
            wait = wait.saturating_mul(2);
            attempt += 1;
        };
        if let Some(change) = self.record(&admission, unavailable) {
            call.breaker(change);
        }
        result
    }

    /// `None` while the breaker is open, except for the one trial after its time.
    fn admit(&self) -> Option<Admission<'_>> {
        let mut breaker = self.breaker();
        let trial = match breaker.open_until {
            None => false,
            Some(until) if breaker.trial_running || Instant::now() < until => return None,
            Some(_) => true,
        };
        breaker.trial_running |= trial;
        Some(Admission {
            resilient: self,
            trial,
        })
    }

    fn record(&self, admission: &Admission<'_>, unavailable: bool) -> Option<Change> {
        let mut breaker = self.breaker();
        // An open breaker is closed by its trial alone: an answer to an operation let through
        // before it opened says nothing about now.
        if !unavailable {
            if !admission.trial && breaker.open_until.is_some() {
                return None;
            }
            breaker.failures = 0;
            return breaker.open_until.take().map(|_| Change::Closed);
        }
        breaker.failures = breaker.failures.saturating_add(1);
        // An operation let through before the breaker opened does not extend its time.
        let opens =
            breaker.open_until.is_none() && breaker.failures >= self.policy.breaker_threshold;
        if !admission.trial && !opens {
            return None;
        }
        breaker.open_until = Some(Instant::now() + self.policy.breaker_open);
        Some(Change::Opened)
    }

    // No code that can panic runs while the lock is held.
    fn breaker(&self) -> MutexGuard<'_, Breaker> {
        self.breaker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
