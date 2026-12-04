//! Bobbin's engine. Pure Rust, no I/O: the app feeds it activity once a minute and acts on what it returns.
pub mod classify;
pub mod engine;
pub mod model;

pub use classify::{Relatedness, WordOverlap};
pub use engine::{Choice, Engine, Outcome, Profile};
pub use model::*;

#[cfg(test)]
mod tests;
