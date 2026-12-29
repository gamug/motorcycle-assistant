use ecta_testkit::{MemoryStore, storage_contract_tests};

storage_contract_tests!(async { (MemoryStore::default(), ()) });
