//! What every key store that can be written must do. All keys here are invented.
//!
//! [`key_store_contract_tests!`](crate::key_store_contract_tests) makes one test of each case.

use ecta_core::{ApiKey, KeyName, KeyStore};

/// Runs every contract case. `$new` is an expression that gives an empty store and a guard that
/// lives as long as it, which clears what the store keeps outside the program. The caller needs
/// `tokio` with `macros`.
#[macro_export]
macro_rules! key_store_contract_tests {
    ($new:expr) => {
        $crate::key_store_contract_tests!(@cases $new;
            a_new_store_holds_no_key
            a_saved_key_is_returned
            saving_again_replaces_the_key
            removal_says_whether_a_key_existed
            the_longest_key_is_kept_whole
        );
    };
    (@cases $new:expr; $($case:ident)+) => {
        $(
            #[tokio::test]
            async fn $case() {
                let (store, _guard) = $new;
                $crate::key_contract::$case(&store).await;
            }
        )+
    };
}

fn key(text: &str) -> ApiKey {
    ApiKey::new(text).expect("a valid key")
}

/// The saved key as text.
async fn saved(store: &impl KeyStore) -> Option<String> {
    store
        .get(KeyName::Llm)
        .await
        .expect("a readable store")
        .map(|key| key.expose().to_owned())
}

pub async fn a_new_store_holds_no_key(store: &impl KeyStore) {
    assert_eq!(saved(store).await, None);
}

pub async fn a_saved_key_is_returned(store: &impl KeyStore) {
    // Characters outside ASCII come back as they were.
    let text = "invented-ñ-€-🔑";
    store.set(KeyName::Llm, &key(text)).await.expect("saved");
    assert_eq!(saved(store).await.as_deref(), Some(text));
}

pub async fn saving_again_replaces_the_key(store: &impl KeyStore) {
    for text in ["invented-first-and-longer", "invented-second"] {
        store.set(KeyName::Llm, &key(text)).await.expect("saved");
    }
    assert_eq!(saved(store).await.as_deref(), Some("invented-second"));
}

pub async fn removal_says_whether_a_key_existed(store: &impl KeyStore) {
    assert_eq!(store.remove(KeyName::Llm).await, Ok(false));
    store
        .set(KeyName::Llm, &key("invented-key"))
        .await
        .expect("saved");
    assert_eq!(store.remove(KeyName::Llm).await, Ok(true));
    assert_eq!(saved(store).await, None);
    assert_eq!(store.remove(KeyName::Llm).await, Ok(false));
}

pub async fn the_longest_key_is_kept_whole(store: &impl KeyStore) {
    let text = "k".repeat(1280);
    store.set(KeyName::Llm, &key(&text)).await.expect("saved");
    assert_eq!(saved(store).await, Some(text));
}
