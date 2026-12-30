//! The key-store contract on the real Windows Credential Manager. Every key is invented, and
//! every credential is named `Ecta-test/...`, unique to its test, and removed when the test ends,
//! passed or not. No other credential is read, listed or removed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use ecta_core::{ApiKey, KeyError, KeyName, KeyStore};
use ecta_keys_windows::WindowsKeyStore;
use ecta_testkit::key_store_contract_tests;
use keyring_core::api::CredentialStoreApi;
use keyring_core::{Entry, Error};
use tokio::runtime::Builder;
use windows_native_keyring_store::Store;

/// Held by each test while it lives: the tests also call Windows themselves, outside the
/// adapter's turn, and a write at the same time as a removal can bring the credential back.
static ONE_TEST: Mutex<()> = Mutex::new(());

fn one_test() -> MutexGuard<'static, ()> {
    ONE_TEST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The credential of one test, removed when dropped.
struct TestCredential {
    prefix: String,
    _turn: Option<MutexGuard<'static, ()>>,
}

impl TestCredential {
    fn new() -> Self {
        let turn = one_test();
        let mut credential = Self::unguarded();
        credential._turn = Some(turn);
        credential
    }

    /// A credential name of a test that already has its turn.
    fn unguarded() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("a clock after 1970")
            .as_nanos();
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        Self {
            prefix: format!("Ecta-test/{}-{now}-{number}", std::process::id()),
            _turn: None,
        }
    }

    fn store(&self) -> WindowsKeyStore {
        WindowsKeyStore::with_prefix(&self.prefix).expect("a store")
    }

    /// The credential itself, as the library sees it.
    fn entry(&self) -> Entry {
        let target = format!("{}/llm-api-key", self.prefix);
        let modifiers = HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
        Store::new()
            .expect("a store")
            .build("ecta", "test", Some(&modifiers))
            .expect("a credential")
    }

    fn exists(&self) -> bool {
        match self.entry().get_attributes() {
            Ok(_) => true,
            Err(Error::NoEntry) => false,
            Err(_) => panic!("Credential Manager cannot be read"),
        }
    }
}

impl Drop for TestCredential {
    fn drop(&mut self) {
        match self.entry().delete_credential() {
            Ok(()) | Err(Error::NoEntry) => {}
            // Not a panic: a test that already fails would abort the others.
            Err(_) => eprintln!("could not remove the credential under {}", self.prefix),
        }
    }
}

fn new_store() -> (WindowsKeyStore, TestCredential) {
    let credential = TestCredential::new();
    (credential.store(), credential)
}

key_store_contract_tests!(new_store());

fn key(text: &str) -> ApiKey {
    ApiKey::new(text).expect("a valid key")
}

#[tokio::test]
async fn a_key_is_saved_under_its_name_for_this_computer_only() {
    let (store, credential) = new_store();
    store
        .set(KeyName::Llm, &key("invented-key"))
        .await
        .expect("saved");
    let attributes = credential.entry().get_attributes().expect("attributes");
    assert_eq!(attributes["persistence"], "Local");
    assert_eq!(
        credential.entry().get_password().expect("saved"),
        "invented-key"
    );
}

#[test]
fn the_credential_is_removed_when_a_test_fails() {
    let credential = TestCredential::new();
    let prefix = credential.prefix.clone();
    let failed = catch_unwind(AssertUnwindSafe(move || {
        credential
            .entry()
            .set_password("invented-key")
            .expect("saved");
        assert!(credential.exists());
        panic!("a failing test");
    }));
    assert!(failed.is_err());
    let _turn = one_test();
    let probe = TestCredential {
        prefix,
        _turn: None,
    };
    assert!(!probe.exists());
}

#[test]
fn stores_of_one_program_do_not_undo_each_others_removals() {
    let _turn = one_test();
    // Their guards remove whatever the test leaves, one at a time.
    let credentials: Vec<_> = (0..16).map(|_| TestCredential::unguarded()).collect();
    thread::scope(|scope| {
        for credential in &credentials {
            let store = credential.store();
            scope.spawn(move || {
                let runtime = Builder::new_current_thread()
                    .enable_time()
                    .build()
                    .expect("a runtime");
                runtime.block_on(async {
                    for _ in 0..25 {
                        store
                            .set(KeyName::Llm, &key("invented-key"))
                            .await
                            .expect("saved");
                        store.remove(KeyName::Llm).await.expect("removed");
                    }
                });
            });
        }
    });
    let left = credentials.iter().filter(|c| c.exists()).count();
    assert_eq!(left, 0, "removed credentials came back");
}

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

#[tokio::test]
async fn an_unusable_saved_key_is_an_error_that_shows_nothing_of_it() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        tracing_subscriber::fmt()
            .with_writer(|| PerThread)
            .with_max_level(tracing::Level::TRACE)
            .with_ansi(false)
            .init();
    });
    let (store, credential) = new_store();
    // Text with a line break, then bytes that are no text at all.
    for secret in [&b"z\0e\0\n\0b\0"[..], &b"zebrawood"[..]] {
        credential.entry().set_secret(secret).expect("saved");
        let error = store.get(KeyName::Llm).await.expect_err("unusable");
        assert!(matches!(error, KeyError::Invalid(_)), "{error:?}");
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("zebrawood"), "{shown}");

        let log = String::from_utf8(LOG.take()).expect("UTF-8");
        assert!(log.contains("operation=\"keys.read\""), "{log}");
        assert!(log.contains("ERROR"), "{log}");
        assert!(!log.contains("zebrawood"), "{log}");
    }
}
