//! Every test runs on tokio's paused clock, so the times are exact and nothing really waits.

use std::cell::Cell;
use std::future::{Ready, pending, ready};
use std::time::Duration;

use ecta_resilience::{Error, Failure, Policy, Resilient};
use tokio::time::{Instant, advance, sleep, timeout};

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn resilient() -> Resilient {
    Resilient::new(Policy {
        total_timeout: seconds(10),
        max_attempts: 3,
        first_wait: millis(100),
        breaker_threshold: 5,
        breaker_open: seconds(30),
    })
}

/// The errors of these tests are their own classification.
fn classify(failure: &Failure) -> Failure {
    *failure
}

type Outcome = Result<u32, Error<Failure>>;

/// One call that gets the given answer every time, and counts how often it was asked.
async fn call(resilient: &Resilient, calls: &Cell<u32>, answer: Result<u32, Failure>) -> Outcome {
    resilient
        .run("test.call", classify, || {
            calls.set(calls.get() + 1);
            ready(answer)
        })
        .await
}

async fn fail(resilient: &Resilient, times: u32, failure: Failure) {
    let calls = Cell::new(0);
    for _ in 0..times {
        let result = call(resilient, &calls, Err(failure)).await;
        assert_eq!(result, Err(Error::Failed(failure)));
    }
}

/// Whether the breaker lets a call through, asked with one that succeeds.
async fn lets_through(resilient: &Resilient) -> bool {
    let calls = Cell::new(0);
    match call(resilient, &calls, Ok(1)).await {
        Ok(_) => true,
        Err(Error::Open) => {
            assert_eq!(calls.get(), 0, "an open breaker calls nothing");
            false
        }
        Err(other) => panic!("{other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn a_success_is_not_repeated() {
    let calls = Cell::new(0);
    let started = Instant::now();
    assert_eq!(call(&resilient(), &calls, Ok(7)).await, Ok(7));
    assert_eq!((calls.get(), started.elapsed()), (1, Duration::ZERO));
}

#[tokio::test(start_paused = true)]
async fn a_busy_failure_is_tried_three_times_with_growing_waits() {
    let resilient = resilient();
    let mut at = Vec::new();
    let started = Instant::now();
    let result: Outcome = resilient
        .run("test.call", classify, || {
            at.push(started.elapsed());
            ready(Err(Failure::Busy))
        })
        .await;
    assert_eq!(result, Err(Error::Failed(Failure::Busy)));
    assert_eq!(at, [millis(0), millis(100), millis(300)]);
}

#[tokio::test(start_paused = true)]
async fn a_later_attempt_may_succeed() {
    let resilient = resilient();
    let mut calls = 0;
    let result: Outcome = resilient
        .run("test.call", classify, || {
            calls += 1;
            ready(if calls < 3 {
                Err(Failure::Busy)
            } else {
                Ok(calls)
            })
        })
        .await;
    assert_eq!(result, Ok(3));
}

#[tokio::test(start_paused = true)]
async fn other_failures_are_not_retried() {
    for failure in [Failure::Unavailable, Failure::Refused] {
        let calls = Cell::new(0);
        let result = call(&resilient(), &calls, Err(failure)).await;
        assert_eq!(result, Err(Error::Failed(failure)));
        assert_eq!(calls.get(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn the_total_limit_covers_every_attempt_and_wait() {
    let resilient = resilient();
    let mut calls = 0;
    let started = Instant::now();
    let result: Outcome = resilient
        .run("test.call", classify, || {
            calls += 1;
            async {
                sleep(seconds(4)).await;
                Err(Failure::Busy)
            }
        })
        .await;
    assert_eq!(result, Err(Error::TimedOut));
    assert_eq!((calls, started.elapsed()), (3, seconds(10)));
}

#[tokio::test(start_paused = true)]
async fn a_hanging_operation_times_out_and_is_not_retried() {
    let resilient = resilient();
    let mut calls = 0;
    let started = Instant::now();
    let result: Outcome = resilient
        .run("test.call", classify, || {
            calls += 1;
            pending()
        })
        .await;
    assert_eq!(result, Err(Error::TimedOut));
    assert_eq!((calls, started.elapsed()), (1, seconds(10)));
}

#[tokio::test(start_paused = true)]
async fn no_wait_starts_that_would_pass_the_limit() {
    let resilient = resilient();
    let started = Instant::now();
    let result: Outcome = resilient
        .run("test.call", classify, || async {
            sleep(millis(9_950)).await;
            Err(Failure::Busy)
        })
        .await;
    assert_eq!(result, Err(Error::Failed(Failure::Busy)));
    assert_eq!(started.elapsed(), millis(9_950));
}

#[tokio::test(start_paused = true)]
async fn the_last_step_is_never_cut_off() {
    let result: Outcome = resilient()
        .run_then(
            "test.call",
            classify,
            || ready(Ok(1)),
            |prepared| async move {
                sleep(seconds(20)).await;
                Ok(prepared + 1)
            },
        )
        .await;
    assert_eq!(result, Ok(2));
}

#[tokio::test(start_paused = true)]
async fn a_busy_last_step_runs_the_whole_operation_again() {
    let prepared = Cell::new(0);
    let result: Outcome = resilient()
        .run_then(
            "test.call",
            classify,
            || {
                prepared.set(prepared.get() + 1);
                ready(Ok(prepared.get()))
            },
            |attempt| -> Ready<Result<u32, Failure>> {
                ready(if attempt < 2 {
                    Err(Failure::Busy)
                } else {
                    Ok(attempt)
                })
            },
        )
        .await;
    assert_eq!((result, prepared.get()), (Ok(2), 2));
}

#[tokio::test(start_paused = true)]
async fn five_unavailable_operations_in_a_row_open_the_breaker_for_thirty_seconds() {
    for failure in [Failure::Unavailable, Failure::Busy] {
        let resilient = resilient();
        // Four operations, though a busy one takes three attempts each.
        fail(&resilient, 4, failure).await;
        assert!(lets_through(&resilient).await);
        fail(&resilient, 5, failure).await;
        assert!(!lets_through(&resilient).await);
        advance(millis(29_999)).await;
        assert!(!lets_through(&resilient).await);
        advance(millis(1)).await;
        assert!(lets_through(&resilient).await);
    }
}

#[tokio::test(start_paused = true)]
async fn timeouts_open_the_breaker() {
    let resilient = resilient();
    for _ in 0..5 {
        let result: Outcome = resilient.run("test.call", classify, pending).await;
        assert_eq!(result, Err(Error::TimedOut));
    }
    assert!(!lets_through(&resilient).await);
}

#[tokio::test(start_paused = true)]
async fn an_answer_starts_the_count_again() {
    let resilient = resilient();
    fail(&resilient, 4, Failure::Unavailable).await;
    fail(&resilient, 1, Failure::Refused).await;
    fail(&resilient, 4, Failure::Unavailable).await;
    assert!(lets_through(&resilient).await);
    fail(&resilient, 4, Failure::Unavailable).await;
    assert!(lets_through(&resilient).await);
}

#[tokio::test(start_paused = true)]
async fn a_failed_trial_opens_the_breaker_again() {
    let resilient = resilient();
    fail(&resilient, 5, Failure::Unavailable).await;
    advance(seconds(30)).await;
    fail(&resilient, 1, Failure::Unavailable).await;
    assert!(!lets_through(&resilient).await);
    advance(seconds(30)).await;
    // A refusal is an answer: the trial closes the breaker.
    fail(&resilient, 1, Failure::Refused).await;
    fail(&resilient, 4, Failure::Unavailable).await;
    assert!(lets_through(&resilient).await);
}

#[tokio::test(start_paused = true)]
async fn only_one_trial_runs_and_a_cancelled_one_gives_up_its_place() {
    let resilient = resilient();
    fail(&resilient, 5, Failure::Unavailable).await;
    advance(seconds(30)).await;

    let trial = resilient.run("test.call", classify, pending::<Result<u32, Failure>>);
    let meanwhile = async {
        assert!(!lets_through(&resilient).await);
    };
    // Gives up on the trial while it runs, which drops it.
    let cancelled = timeout(seconds(1), async { tokio::join!(trial, meanwhile) }).await;
    assert!(cancelled.is_err());

    assert!(lets_through(&resilient).await);
}

/// An operation that is let through at once and gives its answer after `after`. It waits in its
/// last step, which the time limit does not cut off.
async fn late(resilient: &Resilient, after: Duration, answer: Result<u32, Failure>) -> Outcome {
    resilient
        .run_then(
            "test.call",
            classify,
            || ready(Ok(())),
            |()| async move {
                sleep(after).await;
                answer
            },
        )
        .await
}

#[tokio::test(start_paused = true)]
async fn a_late_failure_does_not_extend_the_open_time() {
    let resilient = resilient();
    // The first is let through before the second opens the breaker.
    tokio::join!(
        late(&resilient, seconds(20), Err(Failure::Unavailable)),
        fail(&resilient, 5, Failure::Unavailable),
    )
    .0
    .expect_err("the late operation fails");
    advance(seconds(10)).await;
    assert!(lets_through(&resilient).await, "30 s after the opening");
}

#[tokio::test(start_paused = true)]
async fn a_late_answer_does_not_close_the_breaker() {
    for answer in [Ok(1), Err(Failure::Refused)] {
        let resilient = resilient();
        let (result, ()) = tokio::join!(
            late(&resilient, seconds(20), answer),
            fail(&resilient, 5, Failure::Unavailable),
        );
        assert_eq!(result, answer.map_err(Error::Failed));
        assert!(!lets_through(&resilient).await);
        advance(seconds(10)).await;
        // The trial still decides.
        fail(&resilient, 1, Failure::Unavailable).await;
        assert!(!lets_through(&resilient).await);
    }
}
