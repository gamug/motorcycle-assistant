/// An invented catalog file. No brand or model in it exists. It has a brand of two words, a model
/// that shares its family and number with a longer one, the same engine number under two brands,
/// text in parentheses, a name that is only a number and an old name that covers two motorcycles.
pub const CATALOG_JSON: &str = r#"{
  "schema": 1,
  "version": 1,
  "entries": [
    {
      "id": "kestrel-200",
      "brand": "Kestrel",
      "model": "200",
      "aliases": [],
      "sources": [{ "brand": "kestrel", "model": "200" }]
    },
    {
      "id": "kestrel-sport-400",
      "brand": "Kestrel",
      "model": "Sport 400",
      "aliases": ["KS 400"],
      "sources": [{ "brand": "kestrel", "model": "sport 400" }]
    },
    {
      "id": "lumo-cargo-150",
      "brand": "Lumo",
      "model": "Cargo 150",
      "aliases": ["Águila 150"],
      "sources": [{ "brand": "lumo", "model": "cargo 150 - cargo 150 (s)" }]
    },
    {
      "id": "lumo-cargo-150s",
      "brand": "Lumo",
      "model": "Cargo 150 (S)",
      "aliases": [],
      "sources": [{ "brand": "lumo", "model": "cargo 150 - cargo 150 (s)" }]
    },
    {
      "id": "norvik-trail-250",
      "brand": "Norvik",
      "model": "Trail 250",
      "aliases": ["TR 250"],
      "sources": [
        { "brand": "norvik", "model": "trail 250" },
        { "brand": "norvik", "model": "trail-250cc" }
      ]
    },
    {
      "id": "norvik-trail-ns250",
      "brand": "Norvik",
      "model": "Trail NS250",
      "aliases": [],
      "sources": [{ "brand": "norvik", "model": "trail ns250" }]
    },
    {
      "id": "tal-vex-vstrike-400",
      "brand": "Tal Vex",
      "model": "VStrike 400",
      "aliases": [],
      "sources": [{ "brand": "tal-vex", "model": "vstrike 400" }]
    }
  ]
}
"#;
