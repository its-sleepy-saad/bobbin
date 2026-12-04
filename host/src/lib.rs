//! Bobbin's host: the engine's surroundings, independent of the window toolkit.
pub mod db;
pub mod service;
pub mod win;
pub mod ws;

pub use service::{Service, Settings, Ui};

#[cfg(test)]
mod tests;
