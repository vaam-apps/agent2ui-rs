#![doc = include_str!("../README.md")]

mod engine;
mod resolve;

#[cfg(test)]
mod tests;

pub use engine::Engine;
pub use resolve::MAX_DEPTH;
