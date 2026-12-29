use std::collections::BTreeMap;
use std::fs;

use ecta_core::{Settings, SettingsError};

const DEFAULT_URL: &str = "https://api.deepseek.com";
const DEFAULT_MODEL: &str = "deepseek-flash";
/// Names whose values are secret: provider keys and the private link to the manuals.
const SECRET_NAMES: [&str; 4] = [
    "LLM_API_KEY",
    "AWS_ACCESS_KEY_ID",
    "AWS_SECRET_ACCESS_KEY",
    "MANUALS_SOURCE_URL",
];
/// The only names an error may hold.
const KNOWN_NAMES: [&str; 3] = ["LLM_URL", "LLM_MODEL", "LLM_THINKING"];
/// An invented value that must never appear in an error.
const SECRET: &str = "invented-secret-7f3a";

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn load(content: &str) -> Result<Settings, SettingsError> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("settings.json");
    fs::write(&path, content).unwrap();
    Settings::load(&path)
}

fn assert_no_secret(error: &SettingsError) {
    for text in [error.to_string(), format!("{error:?}")] {
        assert!(!text.contains(SECRET), "{text}");
    }
}

fn refused_field(result: Result<Settings, SettingsError>) -> String {
    let error = result.expect_err("the settings must be refused");
    assert_no_secret(&error);
    let message = error.to_string();
    match error {
        SettingsError::Invalid { field, .. } => {
            let field = field.to_string();
            // Without this, a field taken from the input would pass the next check.
            assert!(KNOWN_NAMES.contains(&field.as_str()), "{field}");
            assert!(message.contains(&field), "{message}");
            field
        }
        other => panic!("expected an invalid field, got {other:?}"),
    }
}

fn assert_unknown_name(content: &str) {
    let error = load(content).expect_err("the settings must be refused");
    assert_no_secret(&error);
    assert!(
        matches!(error, SettingsError::UnknownName),
        "{content}: {error:?}"
    );
    // The allowed names are ours, not input, and help to find the mistake.
    let message = error.to_string();
    for name in KNOWN_NAMES {
        assert!(message.contains(name), "{message}");
    }
}

fn assert_defaults(settings: &Settings) {
    assert_eq!(settings.llm_url(), DEFAULT_URL);
    assert_eq!(settings.llm_model(), DEFAULT_MODEL);
    assert!(!settings.llm_thinking());
}

#[test]
fn an_empty_map_gives_the_defaults() {
    assert_defaults(&Settings::from_map(&map(&[])).unwrap());
    assert_defaults(&Settings::default());
}

#[test]
fn an_empty_value_gives_the_default() {
    let values = map(&[("LLM_URL", ""), ("LLM_MODEL", "  "), ("LLM_THINKING", "")]);
    assert_defaults(&Settings::from_map(&values).unwrap());
}

#[test]
fn a_map_sets_every_setting_and_ignores_other_names() {
    let values = map(&[
        ("LLM_URL", " https://llm.example.com/v1 "),
        ("LLM_MODEL", "invented-model"),
        ("LLM_THINKING", "true"),
        ("LLM_API_KEY", SECRET),
        ("PATH", "C:\\Windows"),
    ]);
    let settings = Settings::from_map(&values).unwrap();
    assert_eq!(settings.llm_url(), "https://llm.example.com/v1");
    assert_eq!(settings.llm_model(), "invented-model");
    assert!(settings.llm_thinking());
    assert!(!format!("{settings:?}").contains(SECRET));
}

#[test]
fn an_invalid_value_names_its_field() {
    for (name, value) in [
        ("LLM_URL", "not a url"),
        ("LLM_MODEL", "two words"),
        ("LLM_MODEL", "model\u{7}"),
        ("LLM_THINKING", "maybe"),
    ] {
        let field = refused_field(Settings::from_map(&map(&[(name, value)])));
        assert_eq!(field, name, "{value:?}");
    }
}

#[test]
fn https_and_loopback_http_addresses_are_accepted() {
    for url in [
        DEFAULT_URL,
        "https://llm.example.com:8443/v1/",
        "https://[2001:db8::1]/v1",
        "http://localhost",
        "http://LocalHost:8080/v1",
        "http://127.0.0.1:1234",
        "http://127.5.6.7/",
        "http://[::1]:9000/v1",
    ] {
        let settings = Settings::from_map(&map(&[("LLM_URL", url)]));
        assert_eq!(settings.expect(url).llm_url(), url);
    }
}

#[test]
fn a_non_loopback_http_address_is_refused() {
    for url in [
        "http://api.deepseek.com",
        "http://192.168.1.10:8080",
        "http://0.0.0.0",
        "http://[2001:db8::1]",
        "http://localhost.example.com",
        "http://127.0.0.1.example.com",
        // IPv4 loopback written as IPv6 is not accepted.
        "http://[::ffff:127.0.0.1]",
    ] {
        let field = refused_field(Settings::from_map(&map(&[("LLM_URL", url)])));
        assert_eq!(field, "LLM_URL", "{url}");
    }
}

#[test]
fn a_malformed_or_disguised_address_is_refused() {
    for url in [
        "api.deepseek.com",
        "ftp://localhost",
        "file:///c:/temp",
        "https://",
        "https:///v1",
        "https://:443",
        "https://user@example.com",
        "http://127.0.0.1@example.com",
        "http://example.com\\@127.0.0.1",
        "http://127.0.0.1\\.example.com",
        "http://127.0.0.1%2eexample.com",
        "http://127.0.0.1#.example.com",
        "http://localhost?host=example.com",
        "https://exa mple.com",
        "https://example.com/a\nb",
        "https://exámple.com",
        "https://example.com:",
        "https://example.com:port",
        "https://example.com:70000",
        "https://example.com:+443",
        "https://example.com:443:443",
        "http://[::1",
        "http://[::1]example.com",
        "http://[localhost]",
    ] {
        let field = refused_field(Settings::from_map(&map(&[("LLM_URL", url)])));
        assert_eq!(field, "LLM_URL", "{url:?}");
    }
}

#[test]
fn port_zero_is_refused() {
    for url in [
        "https://example.com:0",
        "https://example.com:00",
        "http://localhost:0",
        "http://[::1]:0/v1",
    ] {
        let field = refused_field(Settings::from_map(&map(&[("LLM_URL", url)])));
        assert_eq!(field, "LLM_URL", "{url}");
    }
}

#[test]
fn a_file_sets_every_setting() {
    let settings = load(
        r#"{"LLM_URL": "http://127.0.0.1:1234", "LLM_MODEL": "invented-model", "LLM_THINKING": true}"#,
    )
    .unwrap();
    assert_eq!(settings.llm_url(), "http://127.0.0.1:1234");
    assert_eq!(settings.llm_model(), "invented-model");
    assert!(settings.llm_thinking());
}

#[test]
fn a_file_may_start_with_a_byte_order_mark_and_use_crlf() {
    let settings = load("\u{feff}{\r\n  \"LLM_MODEL\": \"invented-model\"\r\n}\r\n").unwrap();
    assert_eq!(settings.llm_model(), "invented-model");
}

#[test]
fn a_missing_file_gives_the_defaults() {
    let folder = tempfile::tempdir().unwrap();
    assert_defaults(&Settings::load(&folder.path().join("settings.json")).unwrap());
}

#[test]
fn an_unreadable_file_is_an_error_and_not_the_defaults() {
    let folder = tempfile::tempdir().unwrap();
    let result = Settings::load(folder.path());
    assert!(
        matches!(result, Err(SettingsError::Unreadable(_))),
        "{result:?}"
    );
}

#[test]
fn a_file_with_an_invalid_value_names_its_field() {
    for (content, name) in [
        (r#"{"LLM_URL": "http://example.com"}"#, "LLM_URL"),
        (r#"{"LLM_URL": 5}"#, "LLM_URL"),
        (r#"{"LLM_MODEL": null}"#, "LLM_MODEL"),
        (r#"{"LLM_THINKING": "true"}"#, "LLM_THINKING"),
    ] {
        assert_eq!(refused_field(load(content)), name, "{content}");
    }
}

#[test]
fn an_unknown_name_is_refused_without_repeating_it() {
    assert_unknown_name(r#"{"LLM_URl": "https://example.com"}"#);
    assert_unknown_name(&format!(r#"{{"{SECRET}": "x"}}"#));
    assert_unknown_name(&format!(r#"{{"LLM_MODEL": "m", "{SECRET}": true}}"#));
    assert_unknown_name(&format!(r#"{{"{SECRET}": 1, "{SECRET}": 2}}"#));
}

#[test]
fn a_name_given_twice_is_refused() {
    for (content, name) in [
        (
            r#"{"LLM_URL": "https://a.example.com", "LLM_URL": "https://b.example.com"}"#,
            "LLM_URL",
        ),
        (r#"{"LLM_MODEL": "a", "LLM_MODEL": "a"}"#, "LLM_MODEL"),
        (r#"{"LLM_MODEL": "", "LLM_MODEL": "b"}"#, "LLM_MODEL"),
        (
            r#"{"LLM_THINKING": true, "LLM_THINK\u0049NG": false}"#,
            "LLM_THINKING",
        ),
    ] {
        assert_eq!(refused_field(load(content)), name, "{content}");
    }
}

#[test]
fn a_file_that_is_not_one_json_object_is_refused() {
    let broken = load("{\n\"LLM_MODEL\": }");
    assert!(
        matches!(broken, Err(SettingsError::Syntax { line: 2, .. })),
        "{broken:?}"
    );
    let list = load("[]");
    assert!(matches!(list, Err(SettingsError::NotAnObject)), "{list:?}");
}

#[test]
fn a_file_never_holds_a_secret() {
    for name in SECRET_NAMES {
        assert_unknown_name(&format!(r#"{{"{name}": "{SECRET}"}}"#));
    }
}

#[test]
fn no_error_prints_a_secret_value() {
    let mut results = Vec::new();
    for name in SECRET_NAMES {
        results.push(load(&format!(r#"{{"{name}": "{SECRET}"}}"#)));
    }
    for name in ["LLM_URL", "LLM_MODEL", "LLM_THINKING"] {
        // A secret pasted into the wrong setting, with a space so that every field refuses it.
        let value = format!("{SECRET} x");
        results.push(Settings::from_map(&map(&[(name, &value)])));
        results.push(load(&format!(r#"{{"{name}": ["{SECRET}"]}}"#)));
    }
    let url = format!("https://user:{SECRET}@example.com");
    results.push(Settings::from_map(&map(&[("LLM_URL", &url)])));
    results.push(load(&format!(r#"{{"LLM_THINKING": "{SECRET}"}}"#)));
    results.push(load(&format!(r#"{{"LLM_MODEL": "{SECRET}" "#)));
    results.push(load(&format!(r#""{SECRET}""#)));
    // A secret pasted where a name goes.
    results.push(load(&format!(r#"{{"{SECRET}": "x"}}"#)));
    results.push(load(&format!(r#"{{"{SECRET}": 1, "{SECRET}": 2}}"#)));
    results.push(load(&format!(r#"{{"{SECRET}": }}"#)));
    results.push(load(&format!(r#"["{SECRET}"]"#)));

    for result in results {
        assert_no_secret(&result.expect_err("the settings must be refused"));
    }
}
