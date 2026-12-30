//! The key type and the rule that chooses a key. Every key here is invented.

use std::collections::BTreeMap;

use ecta_core::{ApiKey, KeyError, KeyName, KeySource, KeyStore, Settings, choose_llm_key};
use ecta_testkit::MemoryKeyStore;

const SAVED: &str = "invented-saved-key";
const DEFAULT: &str = "invented-default-key";

fn key(text: &str) -> ApiKey {
    ApiKey::new(text).expect("a valid key")
}

fn settings(url: &str) -> Settings {
    let values = BTreeMap::from([("LLM_URL".to_owned(), url.to_owned())]);
    Settings::from_map(&values).expect("a valid address")
}

/// The chosen key and where it came from, with the invented default.
async fn chosen(store: &impl KeyStore, url: &str) -> Option<(String, KeySource)> {
    choose_llm_key(store, Some(&key(DEFAULT)), &settings(url))
        .await
        .expect("a readable store")
        .map(|chosen| (chosen.key.expose().to_owned(), chosen.source))
}

#[tokio::test]
async fn a_saved_key_wins_over_the_default() {
    let store = MemoryKeyStore::default();
    store.set(KeyName::Llm, &key(SAVED)).await.expect("saved");
    assert_eq!(
        chosen(&store, "https://api.deepseek.com").await,
        Some((SAVED.to_owned(), KeySource::Saved))
    );
}

#[tokio::test]
async fn removing_the_saved_key_returns_to_the_default() {
    let store = MemoryKeyStore::default();
    store.set(KeyName::Llm, &key(SAVED)).await.expect("saved");
    assert_eq!(store.remove(KeyName::Llm).await, Ok(true));
    assert_eq!(
        chosen(&store, "https://api.deepseek.com").await,
        Some((DEFAULT.to_owned(), KeySource::Default))
    );
}

// That a rejected key does not fall back is guaranteed by the signature of `choose_llm_key`: it
// takes no answer of the provider, so no rejection can change its choice. This test shows only
// that asking again gives the saved key.
#[tokio::test]
async fn a_saved_key_stays_chosen_when_asked_again() {
    let store = MemoryKeyStore::default();
    store.set(KeyName::Llm, &key(SAVED)).await.expect("saved");
    let url = "https://api.deepseek.com";
    let first = chosen(&store, url).await;
    assert_eq!(chosen(&store, url).await, first);
    assert_eq!(first, Some((SAVED.to_owned(), KeySource::Saved)));
}

#[tokio::test]
async fn a_read_error_is_returned_and_not_replaced_by_the_default() {
    let store = MemoryKeyStore::failing();
    let result = choose_llm_key(
        &store,
        Some(&key(DEFAULT)),
        &settings("https://api.deepseek.com"),
    )
    .await;
    assert!(matches!(result, Err(KeyError::Backend(_))), "{result:?}");
}

#[tokio::test]
async fn the_default_belongs_to_its_own_address_only() {
    let store = MemoryKeyStore::default();
    for url in [
        "https://api.deepseek.com",
        "https://api.deepseek.com/",
        "https://api.deepseek.com/v1",
        "https://api.deepseek.com:443/v1",
    ] {
        assert_eq!(
            chosen(&store, url).await,
            Some((DEFAULT.to_owned(), KeySource::Default)),
            "{url}"
        );
    }
    for url in [
        "https://api.deepseek.com.example.org",
        "https://api.deepseek.com./v1",
        "https://api.deepseek.community",
        "https://example.org/api.deepseek.com",
        "https://deepseek.com",
        "https://eu.api.deepseek.com",
        "https://api.deepseek.com:8443",
        "https://localhost",
        "http://127.0.0.1:443",
    ] {
        assert_eq!(chosen(&store, url).await, None, "{url}");
    }
}

#[tokio::test]
async fn a_saved_key_is_used_for_any_address() {
    let store = MemoryKeyStore::default();
    store.set(KeyName::Llm, &key(SAVED)).await.expect("saved");
    assert_eq!(
        chosen(&store, "https://example.org").await,
        Some((SAVED.to_owned(), KeySource::Saved))
    );
}

#[tokio::test]
async fn without_a_saved_key_or_a_default_there_is_none() {
    let store = MemoryKeyStore::default();
    let settings = settings("https://api.deepseek.com");
    let result = choose_llm_key(&store, None, &settings).await;
    assert!(matches!(result, Ok(None)), "{result:?}");
}

#[test]
fn a_key_shows_nothing_of_itself() {
    let shown = format!("{:?}", key("invented-zebrawood"));
    assert!(!shown.contains("zebrawood"), "{shown}");
}

#[test]
fn an_unusable_key_is_refused_without_repeating_it() {
    let long = "z".repeat(1281);
    for text in ["", "zebrawood key", "zebrawood\n", "zebrawood\u{7}", &long] {
        let error = ApiKey::new(text).expect_err("refused");
        assert!(matches!(error, KeyError::Invalid(_)), "{error:?}");
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("zebrawood"), "{shown}");
        assert!(!shown.contains("zzz"), "{shown}");
    }
    assert!(ApiKey::new("z".repeat(1280)).is_ok());
}
