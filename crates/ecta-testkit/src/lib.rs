//! Test doubles and contract suites. Only a dev-dependency: nothing here ships.

pub mod contract;
pub mod key_contract;
mod keys;
mod memory;

pub use keys::MemoryKeyStore;
pub use memory::MemoryStore;
