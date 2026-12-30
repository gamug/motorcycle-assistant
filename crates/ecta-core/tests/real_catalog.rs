//! The catalog of the repository, as `scripts/catalog_draft.py` wrote it.

use std::path::Path;

use ecta_core::Catalog;

#[test]
fn the_real_catalog_loads_and_is_in_order() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/catalog.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));

    let catalog = Catalog::from_json(&text).expect("a catalog the loader accepts");
    let ids: Vec<&str> = catalog.entries().iter().map(|e| e.id.as_str()).collect();
    assert!(!ids.is_empty());
    assert!(ids.is_sorted(), "the entries are not sorted by id");
    assert!(
        catalog.entries().iter().all(|e| !e.sources.is_empty()),
        "an entry has no source"
    );

    // The catalog does not show its version.
    let file: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert!(file["version"].as_u64() >= Some(1));
}
