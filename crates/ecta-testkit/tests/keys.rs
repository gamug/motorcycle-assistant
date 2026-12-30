//! The key-store contract on the in-memory store.

use ecta_testkit::{MemoryKeyStore, key_store_contract_tests};

key_store_contract_tests!((MemoryKeyStore::default(), ()));
