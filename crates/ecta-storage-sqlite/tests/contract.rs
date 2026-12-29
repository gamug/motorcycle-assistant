use ecta_storage_sqlite::SqliteStore;
use ecta_testkit::storage_contract_tests;

storage_contract_tests!(async {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let store = SqliteStore::open(&folder.path().join("ecta.db"))
        .await
        .expect("a new database opens");
    (store, folder)
});
