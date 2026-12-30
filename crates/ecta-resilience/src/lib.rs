//! Runs a call to something outside the program with a time limit, bounded retries with growing
//! waits, and a circuit breaker. Every adapter that makes such a call uses it.

use std::future::{Future, ready};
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
    pub async fn run<T, E, Fut>(
        &self,
        classify: impl Fn(&E) -> Failure,
        operation: impl FnMut() -> Fut,
    ) -> Result<T, Error<E>>
    where
        Fut: Future<Output = Result<T, E>>,
    {
        self.run_then(classify, operation, |value| ready(Ok(value)))
            .await
    }

    /// Like [`Resilient::run`], for an operation that ends in a step that must not be cut off,
    /// such as a commit: a time limit there would not say whether it happened. That step needs a
    /// limit of its own.
    pub async fn run_then<P, T, E, Prepare, Finish>(
        &self,
        classify: impl Fn(&E) -> Failure,
        mut prepare: impl FnMut() -> Prepare,
        mut finish: impl FnMut(P) -> Finish,
    ) -> Result<T, Error<E>>
    where
        Prepare: Future<Output = Result<P, E>>,
        Finish: Future<Output = Result<T, E>>,
    {
        let admission = self.admit().ok_or(Error::Open)?;
        let deadline = Instant::now() + self.policy.total_timeout;
        let mut wait = self.policy.first_wait;
        let mut attempt = 1;
        let (result, unavailable) = loop {
            let error = match timeout_at(deadline, prepare()).await {
                Err(_) => break (Err(Error::TimedOut), true),
                Ok(Err(error)) => error,
                Ok(Ok(prepared)) => match finish(prepared).await {
                    Ok(value) => break (Ok(value), false),
                    Err(error) => error,
                },
            };
            let failure = classify(&error);
            let again = failure == Failure::Busy
                && attempt < self.policy.max_attempts
                && Instant::now() + wait < deadline;
            if !again {
                break (Err(Error::Failed(error)), failure != Failure::Refused);
            }
            sleep(wait).await;
            wait = wait.saturating_mul(2);
            attempt += 1;
        };
        self.record(&admission, unavailable);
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

    fn record(&self, admission: &Admission<'_>, unavailable: bool) {
        let mut breaker = self.breaker();
        // An open breaker is closed by its trial alone: an answer to an operation let through
        // before it opened says nothing about now.
        if !unavailable {
            if admission.trial || breaker.open_until.is_none() {
                breaker.failures = 0;
                breaker.open_until = None;
            }
            return;
        }
        breaker.failures = breaker.failures.saturating_add(1);
        // An operation let through before the breaker opened does not extend its time.
        let opens =
            breaker.open_until.is_none() && breaker.failures >= self.policy.breaker_threshold;
        if admission.trial || opens {
            breaker.open_until = Some(Instant::now() + self.policy.breaker_open);
        }
    }

    // No code that can panic runs while the lock is held.
    fn breaker(&self) -> MutexGuard<'_, Breaker> {
        self.breaker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
