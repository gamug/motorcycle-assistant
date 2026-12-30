//! Spike: streamed answers from the LLM provider, DeepSeek. Every attempt is recorded in a
//! ledger that limits the calls and the cost, and each answer is saved so that a run resumes.
//!
//! Only invented questions and passages are sent.

pub mod chat;
pub mod ledger;
pub mod run;
pub mod sse;

/// How a run ended when it did not finish.
#[derive(Debug)]
pub enum Stop {
    Interrupted(String),
    Failed(String),
}
