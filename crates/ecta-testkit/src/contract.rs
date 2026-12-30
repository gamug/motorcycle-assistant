//! What every storage implementation must do (`AC-FR020-01`). All text here is invented.
//!
//! [`storage_contract_tests!`](crate::storage_contract_tests) makes one test of each case.

use ecta_core::{
    IndexSettings, Manual, ManualId, Match, NewPassage, Passage, PassageId, PassageStore, Scope,
    StoreError, VectorSearch,
};

/// Runs every contract case. `$new` is an async expression that gives an empty store and a guard
/// that lives as long as it, such as a temporary folder. The caller needs `tokio` with `macros`.
#[macro_export]
macro_rules! storage_contract_tests {
    ($new:expr) => {
        $crate::storage_contract_tests!(@cases $new;
            replacing_a_manual_twice_adds_nothing
            replacing_a_manual_drops_what_it_no_longer_holds
            a_failed_write_leaves_the_earlier_data
            removal_deletes_passages_and_vectors
            search_returns_only_the_chosen_motorcycle_and_general_material
            search_orders_by_score_then_passage_id
            the_first_write_records_the_index_settings
            a_settings_mismatch_is_refused_and_changes_nothing
            invalid_input_is_refused_and_changes_nothing
        );
    };
    (@cases $new:expr; $($case:ident)+) => {
        $(
            #[tokio::test]
            async fn $case() {
                let (store, _guard) = $new.await;
                $crate::contract::$case(&store).await;
            }
        )+
    };
}

fn settings() -> IndexSettings {
    IndexSettings {
        embedding_model: "invented-model".to_owned(),
        dimensions: 3,
        quantization: "float32".to_owned(),
    }
}

/// One change of each of the three things the index records.
fn other_settings() -> [IndexSettings; 3] {
    let mut model = settings();
    model.embedding_model = "another-model".to_owned();
    let mut dimensions = settings();
    dimensions.dimensions = 4;
    let mut quantization = settings();
    quantization.quantization = "int8".to_owned();
    [model, dimensions, quantization]
}

fn id(digit: char) -> ManualId {
    ManualId::new(digit.to_string().repeat(64)).expect("a valid ID")
}

fn passage_id(manual: char, page: u32, chunk: u32) -> PassageId {
    PassageId {
        manual: id(manual),
        page,
        chunk,
    }
}

fn passage(page: u32, chunk: u32, text: &str, vector: [f32; 3]) -> NewPassage {
    NewPassage {
        page,
        chunk,
        text: text.to_owned(),
        ocr: false,
        vector: vector.to_vec(),
    }
}

/// A manual of one catalog entry, or general material when there is none.
fn manual(digit: char, entry: Option<&str>, passages: Vec<NewPassage>) -> Manual {
    Manual {
        id: id(digit),
        file: format!("invented-{digit}.pdf"),
        general: entry.is_none(),
        motorcycles: entry.into_iter().map(str::to_owned).collect(),
        passages,
    }
}

fn first_manual() -> Manual {
    let mut ocr = passage(
        2,
        0,
        "Invented: the blue lever opens the toy.",
        [0.0, 1.0, 0.0],
    );
    ocr.ocr = true;
    manual(
        'a',
        Some("entry-one"),
        vec![
            passage(1, 0, "Invented: turn the red knob twice.", [1.0, 0.0, 0.0]),
            ocr,
        ],
    )
}

fn entry(name: &str) -> Scope {
    Scope::CatalogEntry(name.to_owned())
}

async fn write(store: &impl PassageStore, manual: &Manual) {
    store
        .replace_manual(&settings(), manual)
        .await
        .expect("the write succeeds");
}

async fn search(store: &impl VectorSearch, scope: &Scope) -> Vec<Match> {
    store
        .search(&settings(), &[1.0, 0.0, 0.0], scope, 100)
        .await
        .expect("the search succeeds")
}

fn ids(matches: &[Match]) -> Vec<PassageId> {
    matches.iter().map(|found| found.id.clone()).collect()
}

async fn stored(store: &impl PassageStore, id: &PassageId) -> Option<Passage> {
    store.passage(id).await.expect("the read succeeds")
}

/// Fails unless the store holds exactly [`first_manual`], as far as entry one can see.
async fn holds_only_the_first_manual(store: &(impl PassageStore + VectorSearch)) {
    let found = search(store, &entry("entry-one")).await;
    assert_eq!(ids(&found), [passage_id('a', 1, 0), passage_id('a', 2, 0)]);
    assert_eq!(
        stored(store, &passage_id('a', 1, 0)).await,
        Some(Passage {
            id: passage_id('a', 1, 0),
            text: "Invented: turn the red knob twice.".to_owned(),
            ocr: false,
        })
    );
    assert_eq!(search(store, &Scope::General).await, []);
}

pub async fn replacing_a_manual_twice_adds_nothing(store: &(impl PassageStore + VectorSearch)) {
    write(store, &first_manual()).await;
    let once = search(store, &entry("entry-one")).await;
    write(store, &first_manual()).await;

    assert_eq!(search(store, &entry("entry-one")).await, once);
    holds_only_the_first_manual(store).await;
    let ocr = stored(store, &passage_id('a', 2, 0)).await;
    assert!(ocr.expect("the passage is stored").ocr);
}

pub async fn replacing_a_manual_drops_what_it_no_longer_holds(
    store: &(impl PassageStore + VectorSearch),
) {
    write(store, &first_manual()).await;
    let shorter = manual(
        'a',
        Some("entry-two"),
        vec![passage(3, 1, "Invented: shake the box.", [1.0, 0.0, 0.0])],
    );
    write(store, &shorter).await;

    assert_eq!(search(store, &entry("entry-one")).await, []);
    assert_eq!(
        ids(&search(store, &entry("entry-two")).await),
        [passage_id('a', 3, 1)]
    );
    assert_eq!(stored(store, &passage_id('a', 1, 0)).await, None);
}

pub async fn a_failed_write_leaves_the_earlier_data(store: &(impl PassageStore + VectorSearch)) {
    // Fails only after its first passage, so part of it has been written by then.
    let broken = manual(
        'a',
        Some("entry-two"),
        vec![
            passage(9, 0, "Invented: never to be kept.", [1.0, 0.0, 0.0]),
            passage(9, 0, "Invented: the same place again.", [1.0, 0.0, 0.0]),
        ],
    );
    let [other, ..] = other_settings();
    let failed = store.replace_manual(&other, &broken).await;
    assert!(matches!(failed, Err(StoreError::DuplicatePassage)));
    assert_eq!(stored(store, &passage_id('a', 9, 0)).await, None);

    // The failed first write recorded no settings, so these are still accepted.
    write(store, &first_manual()).await;
    let failed = store.replace_manual(&settings(), &broken).await;
    assert!(matches!(failed, Err(StoreError::DuplicatePassage)));

    holds_only_the_first_manual(store).await;
    assert_eq!(search(store, &entry("entry-two")).await, []);
    assert_eq!(stored(store, &passage_id('a', 9, 0)).await, None);
}

pub async fn removal_deletes_passages_and_vectors(store: &(impl PassageStore + VectorSearch)) {
    write(store, &first_manual()).await;
    let kept = manual(
        'b',
        None,
        vec![passage(1, 0, "Invented: wash your hands.", [1.0, 0.0, 0.0])],
    );
    write(store, &kept).await;

    assert!(store.remove_manual(&id('a')).await.expect("removed"));
    assert!(!store.remove_manual(&id('a')).await.expect("nothing left"));

    assert_eq!(stored(store, &passage_id('a', 1, 0)).await, None);
    assert_eq!(
        ids(&search(store, &entry("entry-one")).await),
        [passage_id('b', 1, 0)]
    );
    assert!(stored(store, &passage_id('b', 1, 0)).await.is_some());
}

pub async fn search_returns_only_the_chosen_motorcycle_and_general_material(
    store: &(impl PassageStore + VectorSearch),
) {
    let one = |text| vec![passage(1, 0, text, [1.0, 0.0, 0.0])];
    write(
        store,
        &manual('a', Some("entry-one"), one("Invented: one.")),
    )
    .await;
    write(
        store,
        &manual('b', Some("entry-two"), one("Invented: two.")),
    )
    .await;
    write(store, &manual('c', None, one("Invented: general."))).await;
    let mut both = manual('d', Some("entry-one"), one("Invented: both."));
    both.motorcycles.insert("entry-two".to_owned());
    write(store, &both).await;

    let found = |manuals: &str| -> Vec<PassageId> {
        manuals.chars().map(|m| passage_id(m, 1, 0)).collect()
    };
    assert_eq!(ids(&search(store, &entry("entry-one")).await), found("acd"));
    assert_eq!(ids(&search(store, &entry("entry-two")).await), found("bcd"));
    assert_eq!(ids(&search(store, &entry("unknown")).await), found("c"));
    assert_eq!(ids(&search(store, &Scope::General).await), found("c"));
}

pub async fn search_orders_by_score_then_passage_id(store: &(impl PassageStore + VectorSearch)) {
    // Written out of order, so the order of writing cannot pass for the order of the answer.
    write(
        store,
        &manual(
            'b',
            None,
            vec![
                passage(1, 0, "Invented: tie b.", [0.0, 5.0, 0.0]),
                passage(2, 0, "Invented: opposite.", [-2.0, 0.0, 0.0]),
            ],
        ),
    )
    .await;
    write(
        store,
        &manual(
            'a',
            None,
            vec![
                passage(10, 0, "Invented: tie on page ten.", [0.0, 5.0, 0.0]),
                passage(2, 1, "Invented: tie, second chunk.", [0.0, 5.0, 0.0]),
                passage(2, 0, "Invented: tie, first chunk.", [0.0, 5.0, 0.0]),
                passage(30, 0, "Invented: best.", [4.0, 0.0, 0.0]),
                passage(31, 0, "Invented: halfway.", [3.0, 4.0, 0.0]),
            ],
        ),
    )
    .await;

    let found = search(store, &Scope::General).await;
    assert_eq!(
        ids(&found),
        [
            passage_id('a', 30, 0),
            passage_id('a', 31, 0),
            passage_id('a', 2, 0),
            passage_id('a', 2, 1),
            passage_id('a', 10, 0),
            passage_id('b', 1, 0),
            passage_id('b', 2, 0),
        ]
    );
    let scores: Vec<f32> = found.iter().map(|m| m.score).collect();
    assert_eq!(scores, [1.0, 0.6, 0.0, 0.0, 0.0, 0.0, -1.0]);
    assert_eq!(search(store, &Scope::General).await, found);

    let three = store
        .search(&settings(), &[1.0, 0.0, 0.0], &Scope::General, 3)
        .await
        .expect("the search succeeds");
    assert_eq!(three, found[..3]);
}

pub async fn the_first_write_records_the_index_settings(
    store: &(impl PassageStore + VectorSearch),
) {
    // An empty index has no settings to disagree with.
    for other in other_settings() {
        let query = vec![1.0; other.dimensions as usize];
        let found = store.search(&other, &query, &Scope::General, 1).await;
        assert_eq!(found.expect("an empty index"), []);
    }

    write(store, &first_manual()).await;
    assert!(store.remove_manual(&id('a')).await.expect("removed"));

    // The settings belong to the index, not to the manuals in it.
    for other in other_settings() {
        let query = vec![1.0; other.dimensions as usize];
        let refused = store.search(&other, &query, &Scope::General, 1).await;
        match refused {
            Err(StoreError::SettingsMismatch {
                stored: recorded,
                given,
            }) => {
                assert_eq!(*recorded, settings());
                assert_eq!(*given, other);
            }
            result => panic!("expected a mismatch, got {result:?}"),
        }
    }
}

pub async fn a_settings_mismatch_is_refused_and_changes_nothing(
    store: &(impl PassageStore + VectorSearch),
) {
    write(store, &first_manual()).await;
    for other in other_settings() {
        let vector = vec![1.0; other.dimensions as usize];
        let new = |digit, text: &str| {
            let mut new = manual(digit, Some("entry-two"), Vec::new());
            new.passages.push(NewPassage {
                page: 1,
                chunk: 0,
                text: text.to_owned(),
                ocr: false,
                vector: vector.clone(),
            });
            new
        };
        // Neither a replacement nor a new manual.
        for refused in [new('a', "Invented: other."), new('b', "Invented: new.")] {
            let result = store.replace_manual(&other, &refused).await;
            assert!(matches!(result, Err(StoreError::SettingsMismatch { .. })));
        }
        let result = store.search(&other, &vector, &Scope::General, 1).await;
        assert!(matches!(result, Err(StoreError::SettingsMismatch { .. })));
    }
    holds_only_the_first_manual(store).await;
    assert_eq!(search(store, &entry("entry-two")).await, []);
}

pub async fn invalid_input_is_refused_and_changes_nothing(
    store: &(impl PassageStore + VectorSearch),
) {
    write(store, &first_manual()).await;
    let bad: [Vec<f32>; 4] = [
        vec![1.0, 0.0],
        vec![f32::NAN, 0.0, 0.0],
        vec![f32::INFINITY, 0.0, 0.0],
        vec![0.0, 0.0, 0.0],
    ];
    for vector in bad {
        let mut broken = first_manual();
        broken.passages[1].vector = vector.clone();
        let result = store.replace_manual(&settings(), &broken).await;
        assert!(matches!(result, Err(StoreError::InvalidInput(_))));
        let result = store.search(&settings(), &vector, &Scope::General, 1).await;
        assert!(matches!(result, Err(StoreError::InvalidInput(_))));
    }
    let empty_model = IndexSettings {
        embedding_model: String::new(),
        ..settings()
    };
    let empty_quantization = IndexSettings {
        quantization: String::new(),
        ..settings()
    };
    for unnamed in [empty_model, empty_quantization] {
        let result = store.replace_manual(&unnamed, &first_manual()).await;
        assert!(matches!(result, Err(StoreError::InvalidInput(_))));
    }
    holds_only_the_first_manual(store).await;
}
