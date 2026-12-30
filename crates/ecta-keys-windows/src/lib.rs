//! The Windows Credential Manager adapter of the key store (`adr-012`).
//!
//! A key is saved as the generic credential `Ecta/<key name>` with `Local` persistence, so Windows
//! does not copy it to other computers. One operation runs at a time in the whole program,
//! whatever the number of stores: a credential removed while Windows writes another can come back.
//! Each operation runs through `ecta-resilience`: at most 10 s, 3 attempts when Windows reports a failure, and a breaker that
//! refuses calls for 30 s after 5 operations in a row could not be served.
//!
//! A call to Windows cannot be stopped. One given up at the time limit goes on and keeps its turn
//! until Windows answers, so a save or removal that reports the limit may still happen.
//!
//! Failures are logged (`adr-016`) as the name of the operation and a stable code, never an
//! error's own text or anything of a key.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use ecta_core::{ApiKey, KeyError, KeyName, KeyStore};
use ecta_resilience::{Error, Failure, Policy, Resilient, Verdict, log_refusal};
use keyring_core::api::CredentialStoreApi;
use keyring_core::{Entry, Error as Keyring};
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;
use windows_native_keyring_store::Store;
use zeroize::Zeroize;

/// The first part of the name of every credential the programs save.
const PREFIX: &str = "Ecta";

/// The turn of the program's one operation on Credential Manager.
static TURN: Semaphore = Semaphore::const_new(1);

fn limits() -> Policy {
    Policy {
        total_timeout: Duration::from_secs(10),
        max_attempts: 3,
        first_wait: Duration::from_millis(100),
        breaker_threshold: 5,
        breaker_open: Duration::from_secs(30),
    }
}

/// Why one attempt failed.
#[derive(Debug)]
enum Fault {
    Windows(Keyring),
    /// The thread that made the call ended without an answer.
    Stopped,
}

/// Keys saved in Windows Credential Manager.
#[derive(Debug)]
pub struct WindowsKeyStore {
    prefix: String,
    store: Arc<Store>,
    calls: Resilient,
    turn: &'static Semaphore,
}

impl WindowsKeyStore {
    /// The keys of the installed programs.
    pub fn new() -> Result<Self, KeyError> {
        Self::with_prefix(PREFIX)
    }

    /// Keys saved as `<prefix>/<key name>`, so that tests leave the real ones alone.
    pub fn with_prefix(prefix: &str) -> Result<Self, KeyError> {
        Self::with_policy(prefix, limits())
    }

    fn with_policy(prefix: &str, policy: Policy) -> Result<Self, KeyError> {
        let store = Store::new().map_err(|_| KeyError::Backend("keys.no_access"))?;
        Ok(Self {
            prefix: prefix.to_owned(),
            store,
            calls: Resilient::new(policy),
            turn: &TURN,
        })
    }

    /// Does the work on the credential of the key, on a thread of its own.
    async fn run<T: Send + 'static>(
        &self,
        operation: &'static str,
        name: KeyName,
        work: impl Fn(&Entry) -> Result<T, Keyring> + Clone + Send + 'static,
    ) -> Result<T, KeyError> {
        let target = format!("{}/{}", self.prefix, name.as_str());
        self.calls
            .run(operation, classify, || {
                let (store, target, work) = (self.store.clone(), target.clone(), work.clone());
                let turn = self.turn;
                async move {
                    let turn = turn.acquire().await.map_err(|_| Fault::Stopped)?;
                    spawn_blocking(move || {
                        // Given back when Windows has answered, not when the caller gave up.
                        let _turn = turn;
                        let modifiers =
                            HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
                        // With a target, the service and user names are not used.
                        let entry = store.build("ecta", "ecta", Some(&modifiers));
                        entry.and_then(|entry| work(&entry)).map_err(scrub)
                    })
                    .await
                    .map_err(|_| Fault::Stopped)?
                    .map_err(Fault::Windows)
                }
            })
            .await
            .map_err(key_error)
    }
}

/// Clears the bytes of a credential that an error may carry.
fn scrub(mut error: Keyring) -> Keyring {
    if let Keyring::BadEncoding(bytes) | Keyring::BadDataFormat(bytes, _) = &mut error {
        bytes.zeroize();
    }
    error
}

fn classify(fault: &Fault) -> Verdict {
    let (failure, code) = match fault {
        // Windows gave an error code of its own: another attempt may do.
        Fault::Windows(Keyring::PlatformFailure(_)) => (Failure::Busy, "keys.platform_failure"),
        Fault::Windows(Keyring::NoStorageAccess(_)) => (Failure::Unavailable, "keys.no_access"),
        Fault::Windows(Keyring::BadEncoding(_) | Keyring::BadDataFormat(..)) => {
            (Failure::Refused, "keys.unreadable")
        }
        Fault::Windows(Keyring::TooLong(..) | Keyring::Invalid(..)) => {
            (Failure::Refused, "keys.invalid")
        }
        Fault::Windows(_) => (Failure::Refused, "keys.failure"),
        Fault::Stopped => (Failure::Unavailable, "keys.stopped"),
    };
    Verdict {
        failure,
        code,
        result_code: None,
    }
}

fn key_error(error: Error<Fault>) -> KeyError {
    match error {
        Error::Open => KeyError::Backend("keys.breaker_open"),
        Error::TimedOut => KeyError::Backend("keys.timed_out"),
        Error::Failed(fault) => match classify(&fault).code {
            "keys.unreadable" => KeyError::Invalid("the saved key cannot be read"),
            "keys.invalid" => KeyError::Invalid("Windows refuses it"),
            code => KeyError::Backend(code),
        },
    }
}

impl KeyStore for WindowsKeyStore {
    async fn get(&self, name: KeyName) -> Result<Option<ApiKey>, KeyError> {
        const OPERATION: &str = "keys.read";
        let saved = self
            .run(OPERATION, name, |entry| match entry.get_password() {
                // Checked here, so that no copy of the text outlives the call.
                Ok(text) => Ok(Some(ApiKey::new(text))),
                Err(Keyring::NoEntry) => Ok(None),
                Err(error) => Err(error),
            })
            .await?;
        saved
            .transpose()
            .inspect_err(|_| log_refusal(OPERATION, "keys.invalid"))
    }

    async fn set(&self, name: KeyName, key: &ApiKey) -> Result<(), KeyError> {
        let key = key.clone();
        self.run("keys.write", name, move |entry| {
            entry.set_password(key.expose())
        })
        .await
    }

    async fn remove(&self, name: KeyName) -> Result<bool, KeyError> {
        self.run("keys.remove", name, |entry| {
            match entry.delete_credential() {
                Ok(()) => Ok(true),
                Err(Keyring::NoEntry) => Ok(false),
                Err(error) => Err(error),
            }
        })
        .await
    }
}

/// Tests of the limits. None of them reads or writes a credential.
#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;

    use super::*;

    fn store(total_timeout: Duration) -> WindowsKeyStore {
        let policy = Policy {
            total_timeout,
            ..limits()
        };
        let mut store = WindowsKeyStore::with_policy("Ecta-test/unused", policy).expect("a store");
        // A turn of its own, so that these tests do not wait for each other.
        store.turn = Box::leak(Box::new(Semaphore::new(1)));
        store
    }

    fn platform_failure() -> Keyring {
        Keyring::PlatformFailure("zebrawood".into())
    }

    #[test]
    fn the_limits_are_the_stated_ones() {
        let limits = limits();
        assert_eq!(limits.total_timeout, Duration::from_secs(10));
        assert_eq!(limits.max_attempts, 3);
        assert_eq!(limits.first_wait, Duration::from_millis(100));
        assert_eq!(limits.breaker_threshold, 5);
        assert_eq!(limits.breaker_open, Duration::from_secs(30));
    }

    #[tokio::test(start_paused = true)]
    async fn a_platform_failure_is_tried_three_times() {
        let store = store(Duration::from_secs(10));
        let attempts = Arc::new(AtomicU32::new(0));
        let counted = attempts.clone();
        let result: Result<(), _> = store
            .run("test.read", KeyName::Llm, move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
                Err(platform_failure())
            })
            .await;
        assert_eq!(result, Err(KeyError::Backend("keys.platform_failure")));
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn waiting_for_a_turn_ends_at_the_time_limit_and_then_the_breaker_opens() {
        let store = store(Duration::from_secs(10));
        let _busy = store.turn.acquire().await.expect("a turn");
        for _ in 0..5 {
            let result: Result<(), _> = store
                .run("test.read", KeyName::Llm, |_| panic!("called out of turn"))
                .await;
            assert_eq!(result, Err(KeyError::Backend("keys.timed_out")));
        }
        let result = store.get(KeyName::Llm).await;
        assert_eq!(
            result.expect_err("refused"),
            KeyError::Backend("keys.breaker_open")
        );
    }

    #[tokio::test]
    async fn a_call_given_up_keeps_its_turn_until_windows_answers() {
        let store = store(Duration::from_millis(50));
        let (answer, waiting) = mpsc::channel::<()>();
        let waiting = Arc::new(Mutex::new(waiting));
        let result = store
            .run("test.read", KeyName::Llm, move |_| {
                let _ = waiting.lock().expect("the receiver").recv();
                Ok(())
            })
            .await;
        assert_eq!(result, Err(KeyError::Backend("keys.timed_out")));
        assert_eq!(store.turn.available_permits(), 0);

        answer.send(()).expect("the call still runs");
        let turn = tokio::time::timeout(Duration::from_secs(5), store.turn.acquire()).await;
        assert!(turn.is_ok());
    }

    #[test]
    fn every_store_takes_the_same_turn() {
        let first = WindowsKeyStore::new().expect("a store");
        let second = WindowsKeyStore::with_prefix("Ecta-test/unused").expect("a store");
        assert!(std::ptr::eq(first.turn, second.turn));
    }

    #[test]
    fn errors_of_windows_become_key_errors_without_their_text() {
        let secret = b"zebrawood".to_vec();
        for (error, expected) in [
            (
                platform_failure(),
                KeyError::Backend("keys.platform_failure"),
            ),
            (
                Keyring::NoStorageAccess("zebrawood".into()),
                KeyError::Backend("keys.no_access"),
            ),
            (
                Keyring::BadEncoding(secret.clone()),
                KeyError::Invalid("the saved key cannot be read"),
            ),
            (
                Keyring::TooLong("zebrawood".to_owned(), 1),
                KeyError::Invalid("Windows refuses it"),
            ),
            (Keyring::NoDefaultStore, KeyError::Backend("keys.failure")),
        ] {
            let error = key_error(Error::Failed(Fault::Windows(scrub(error))));
            assert_eq!(error, expected);
            let shown = format!("{error} {error:?}");
            assert!(!shown.contains("zebrawood"), "{shown}");
        }
    }

    #[test]
    fn the_bytes_an_error_carries_are_cleared() {
        let error = scrub(Keyring::BadEncoding(b"zebrawood".to_vec()));
        assert!(matches!(error, Keyring::BadEncoding(bytes) if bytes.is_empty()));
    }
}
