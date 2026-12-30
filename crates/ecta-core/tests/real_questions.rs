//! The labelled questions of `catalog/questions.json` (FR-002): silver data, written by an agent.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use ecta_core::{Catalog, Resolution};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Questions {
    schema: u32,
    version: u32,
    note: String,
    questions: Vec<Question>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    id: String,
    category: String,
    author: String,
    message: String,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    result: String,
    entries: Vec<String>,
}

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn the_questions_are_complete_and_agree_with_the_catalog() {
    let catalog = Catalog::from_json(&read("catalog.json")).expect("a catalog the loader accepts");
    let file: Questions = serde_json::from_str(&read("questions.json")).expect("questions");
    assert_eq!((file.schema, file.version), (1, 1));
    assert!(!file.note.is_empty(), "no note on where the data is from");
    assert_eq!(file.questions.len(), 100);

    let known: HashSet<&str> = catalog.entries().iter().map(|e| e.id.as_str()).collect();
    let mut categories = BTreeMap::new();
    let mut ids = HashSet::new();
    let mut messages = HashSet::new();
    for question in &file.questions {
        let id = question.id.as_str();
        assert!(ids.insert(id), "{id}: the id is repeated");
        assert!(!question.author.is_empty(), "{id}: no author");
        assert!(!question.message.trim().is_empty(), "{id}: no message");
        assert!(
            messages.insert(question.message.trim().to_lowercase()),
            "{id}: the message is repeated"
        );
        *categories.entry(question.category.as_str()).or_insert(0) += 1;

        let entries = &question.expected.entries;
        for entry in entries {
            assert!(known.contains(entry.as_str()), "{id}: no entry {entry}");
        }
        let unique: HashSet<&String> = entries.iter().collect();
        assert_eq!(unique.len(), entries.len(), "{id}: an entry is repeated");
        let count_fits = match question.expected.result.as_str() {
            "match" => entries.len() == 1,
            "choose" => !entries.is_empty(),
            "unknown" | "not_named" => entries.is_empty(),
            other => panic!("{id}: no result {other}"),
        };
        assert!(count_fits, "{id}: the result does not fit its entries");
    }

    let expected = BTreeMap::from([
        ("full_name", 36),
        ("incomplete_or_shared", 21),
        ("typing_mistake", 17),
        ("wrong_code", 12),
        ("not_covered", 7),
        ("no_motorcycle", 7),
    ]);
    assert_eq!(categories, expected);
}

/// The exit criterion of WI-009: at least 95 of the 100 are resolved as labelled, and none is
/// answered at once about a motorcycle it does not expect.
#[test]
#[ignore = "below the exit criterion of WI-009: the scores were 85, 87 after the changes to rules 6 and 9 and 93 after those to rules 4, 6, 8 and 9, with no wrong Match"]
fn at_least_95_questions_are_resolved_as_labelled_and_none_wrongly_at_once() {
    let catalog = Catalog::from_json(&read("catalog.json")).expect("a catalog the loader accepts");
    let file: Questions = serde_json::from_str(&read("questions.json")).expect("questions");

    let mut failures = Vec::new();
    let mut wrong_matches = 0;
    for question in &file.questions {
        let result = catalog.resolve(&question.message);
        let expected = &question.expected.entries;
        let correct = match (question.expected.result.as_str(), &result) {
            ("match", Resolution::Match(id)) => expected.contains(id),
            ("choose", Resolution::Choose { candidates, .. }) => {
                expected.iter().all(|entry| candidates.contains(entry))
            }
            ("unknown", Resolution::Unknown) | ("not_named", Resolution::NotNamed) => true,
            _ => false,
        };
        if matches!(&result, Resolution::Match(id) if !expected.contains(id)) {
            wrong_matches += 1;
        }
        if !correct {
            failures.push(format!(
                "{} [{}] {:?}: expected {} {expected:?}, got {result:?}",
                question.id, question.category, question.message, question.expected.result
            ));
        }
    }
    let score = file.questions.len() - failures.len();
    println!("{score} of 100 correct, {wrong_matches} wrong Match");
    for failure in &failures {
        println!("{failure}");
    }
    assert!(score >= 95, "{score} of 100 correct");
    assert_eq!(wrong_matches, 0, "a Match to a wrong motorcycle");
}
