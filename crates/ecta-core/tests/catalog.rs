//! Loading the motorcycle catalog. Every brand and model here is invented.

use ecta_core::{Catalog, CatalogError, Entry, Source};
use ecta_testkit::CATALOG_JSON;

/// An entry as JSON, with one source of its own.
fn entry(id: &str, brand: &str, model: &str, aliases: &[&str]) -> String {
    let aliases: Vec<String> = aliases.iter().map(|alias| format!("\"{alias}\"")).collect();
    format!(
        r#"{{"id":"{id}","brand":"{brand}","model":"{model}","aliases":[{}],"sources":[{{"brand":"old","model":"old"}}]}}"#,
        aliases.join(",")
    )
}

fn catalog(entries: &[String]) -> String {
    format!(
        r#"{{"schema":1,"version":1,"entries":[{}]}}"#,
        entries.join(",")
    )
}

fn refusal(text: &str) -> CatalogError {
    Catalog::from_json(text).expect_err("a refused catalog")
}

/// The entry a format error names.
fn format_entry(text: &str) -> Option<String> {
    match refusal(text) {
        CatalogError::Format { entry, .. } => entry,
        other => panic!("not a format error: {other}"),
    }
}

/// A valid catalog of one entry, with one part of it replaced.
fn changed(from: &str, to: &str) -> String {
    let text = catalog(&[entry("lumo-a1", "Lumo", "A1", &["B2"])]);
    assert!(text.contains(from), "{from}");
    text.replacen(from, to, 1)
}

#[test]
fn the_invented_catalog_loads_and_entries_keep_the_order_of_the_file() {
    let invented = Catalog::from_json(CATALOG_JSON).expect("a valid catalog");
    assert_eq!(invented.entries().len(), 7);

    let unsorted = catalog(&[entry("b", "Lumo", "B1", &[]), entry("a", "Lumo", "A1", &[])]);
    let loaded = Catalog::from_json(&unsorted).expect("a valid catalog");

    let ids: Vec<&str> = loaded.entries().iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["b", "a"]);
}

#[test]
fn an_entry_is_found_by_its_id() {
    let catalog = Catalog::from_json(CATALOG_JSON).expect("a valid catalog");

    let found = catalog.entry("norvik-trail-250").expect("a known entry");

    let source = |model: &str| Source {
        brand: "norvik".to_owned(),
        model: model.to_owned(),
    };
    assert_eq!(
        found,
        &Entry {
            id: "norvik-trail-250".to_owned(),
            brand: "Norvik".to_owned(),
            model: "Trail 250".to_owned(),
            aliases: vec!["TR 250".to_owned()],
            sources: vec![source("trail 250"), source("trail-250cc")],
        }
    );
    assert!(catalog.entry("norvik-trail-999").is_none());
    assert!(catalog.entry("").is_none());
}

#[test]
fn an_unknown_field_is_refused() {
    let top = changed(r#""version":1"#, r#""version":1,"extra":1"#);
    assert_eq!(format_entry(&top), None);

    let in_entry = changed(r#""brand":"Lumo""#, r#""brand":"Lumo","manual":"x""#);
    assert_eq!(format_entry(&in_entry).as_deref(), Some("lumo-a1"));

    let in_source = changed(r#""model":"old""#, r#""model":"old","manual":"x""#);
    assert_eq!(format_entry(&in_source).as_deref(), Some("lumo-a1"));

    let message = refusal(&in_entry).to_string();
    assert!(message.contains("lumo-a1"), "{message}");
}

#[test]
fn a_format_error_says_its_cause_and_place_once() {
    let error = refusal("{\n  \"schema\": ,");

    let message = error.to_string();
    assert!(message.contains("expected value"), "{message}");
    assert!(message.contains("line 2 column 13"), "{message}");
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn an_unknown_schema_is_refused() {
    let next = changed(r#""schema":1"#, r#""schema":2"#);
    assert!(matches!(refusal(&next), CatalogError::Schema(2)));

    // A later schema may have other fields: the schema is what gets reported.
    let other_shape = r#"{"schema":7,"motorcycles":{}}"#;
    assert!(matches!(refusal(other_shape), CatalogError::Schema(7)));
}

#[test]
fn an_empty_text_is_refused() {
    let cases = [
        (r#""id":"lumo-a1""#, r#""id":"""#, "id", "#1"),
        (r#""brand":"Lumo""#, r#""brand":"""#, "brand", "lumo-a1"),
        (r#""model":"A1""#, r#""model":"""#, "model", "lumo-a1"),
        (r#"["B2"]"#, r#"[""]"#, "alias", "lumo-a1"),
        (
            r#""brand":"old""#,
            r#""brand":"""#,
            "source brand",
            "lumo-a1",
        ),
        (
            r#""model":"old""#,
            r#""model":"""#,
            "source model",
            "lumo-a1",
        ),
    ];
    for (from, to, expected_field, expected_entry) in cases {
        match refusal(&changed(from, to)) {
            CatalogError::EmptyText { entry, field } => {
                assert_eq!((field, entry.as_str()), (expected_field, expected_entry));
            }
            other => panic!("{expected_field}: {other}"),
        }
    }
}

#[test]
fn a_text_of_only_whitespace_is_empty() {
    for blank in [" ", r"\t\n", "\u{a0}\u{3000}"] {
        let text = changed(r#""model":"A1""#, &format!(r#""model":"{blank}""#));
        assert!(
            matches!(
                refusal(&text),
                CatalogError::EmptyText { field: "model", .. }
            ),
            "{blank:?}"
        );
    }

    let id = changed(r#""id":"lumo-a1""#, r#""id":"  ""#);
    assert!(matches!(
        refusal(&id),
        CatalogError::EmptyText { entry, field: "id" } if entry == "#1"
    ));
}

#[test]
fn a_repeated_id_is_refused() {
    let text = catalog(&[
        entry("lumo-a1", "Lumo", "A1", &[]),
        entry("lumo-a1", "Lumo", "A2", &[]),
    ]);

    assert!(matches!(refusal(&text), CatalogError::DuplicateId(id) if id == "lumo-a1"));
}

#[test]
fn a_source_repeated_within_an_entry_is_refused() {
    let one = r#"{"brand":"old","model":"old"}"#;
    let text = changed(one, &format!("{one},{one}"));

    assert!(matches!(refusal(&text), CatalogError::DuplicateSource(id) if id == "lumo-a1"));
}

#[test]
fn two_entries_with_equal_names_are_refused() {
    // Each pair is equal after lowercase, plain letters and groups: model or alias on both sides.
    // The model and the aliases of an entry.
    type Names = (&'static str, &'static [&'static str]);
    let pairs: [(Names, Names); 8] = [
        (("Trail 250", &[]), ("TRAIL 250", &[])),
        (("Águila 150", &[]), ("aguila-150", &[])),
        (("Sen\u{303}al 1", &[]), ("senal1", &[])),
        (("NS200", &[]), ("ns 200", &[])),
        (("Trail 250", &[]), ("Other", &["trail 250cc"])),
        (("Other", &["TR 9"]), ("Another", &["tr-9"])),
        (("R6(S)", &[]), ("r6s", &[])),
        (("Volt 12 V", &[]), ("volt 40 mm", &[])),
    ];
    for (index, ((model, aliases), (other_model, other_aliases))) in pairs.into_iter().enumerate() {
        let text = catalog(&[
            entry("first", "Tal Vex", model, aliases),
            entry("second", "TAL-VEX", other_model, other_aliases),
        ]);
        match refusal(&text) {
            CatalogError::DuplicateName { first, second } => {
                assert_eq!((first.as_str(), second.as_str()), ("first", "second"));
            }
            other => panic!("pair {index}: {other}"),
        }
    }
}

#[test]
fn equal_names_are_refused_whatever_the_brands() {
    let text = catalog(&[
        entry("lumo-a1", "Lumo", "A1", &[]),
        entry("norvik-a1", "Norvik", "a-1", &[]),
    ]);

    assert!(matches!(
        refusal(&text),
        CatalogError::DuplicateName { first, second } if first == "lumo-a1" && second == "norvik-a1"
    ));
}

#[test]
fn names_that_stay_different_after_the_rules_are_accepted() {
    let text = catalog(&[
        entry("a", "Lumo", "VStrike 400", &["vstrike 400"]),
        // Groups are compared as they are: joining them is a rule of resolution, not of loading.
        entry("b", "Lumo", "V Strike 400", &[]),
        entry("c", "Lumo", "VStrike 40", &[]),
    ]);

    assert!(Catalog::from_json(&text).is_ok());
}

#[test]
fn text_that_is_not_the_format_is_refused() {
    let one = entry("lumo-a1", "Lumo", "A1", &[]);
    let cases = [
        String::new(),
        "null".to_owned(),
        "not json".to_owned(),
        "[1,1,[]]".to_owned(),
        r#"{"version":1,"entries":[]}"#.to_owned(),
        r#"{"schema":1,"entries":[]}"#.to_owned(),
        r#"{"schema":1,"version":1}"#.to_owned(),
        r#"{"schema":"1","version":1,"entries":[]}"#.to_owned(),
        r#"{"schema":1,"version":-1,"entries":[]}"#.to_owned(),
        r#"{"schema":1,"schema":1,"version":1,"entries":[]}"#.to_owned(),
        r#"{"schema":1,"version":1,"entries":[]} {}"#.to_owned(),
        catalog(&[r#"["lumo-a1","Lumo","A1",[],[]]"#.to_owned()]),
        catalog(std::slice::from_ref(&one))
            .replace(r#"{"brand":"old","model":"old"}"#, r#"["a","b"]"#),
        catalog(std::slice::from_ref(&one)).replace(r#""aliases":[],"#, ""),
        catalog(std::slice::from_ref(&one)).replace(r#""Lumo""#, "7"),
        "[".repeat(1_000_000),
        format!(r#"{{"schema":1,"x":{}"#, "[".repeat(1_000_000)),
        format!(
            r#"{{"schema":1,"version":1,"entries":[{}"#,
            r#"{"id":"#.repeat(100_000)
        ),
    ];
    for text in cases {
        let start: String = text.chars().take(80).collect();
        assert!(
            matches!(refusal(&text), CatalogError::Format { .. }),
            "{start}"
        );
    }
}

#[test]
fn a_very_large_catalog_is_checked_to_its_end() {
    let mut entries: Vec<String> = (0..50_000)
        .map(|n| entry(&format!("lumo-{n}"), "Lumo", &format!("M {n}"), &[]))
        .collect();
    entries.push(entry("lumo-last", "Lumo", "m-0", &[]));

    assert!(matches!(
        refusal(&catalog(&entries)),
        CatalogError::DuplicateName { .. }
    ));
}
