//! Code commun aux scènes Slint et Rust natif (S1-b) : écrans, cadre natif, ressort, catalogue, mesures et banc.
//! La scène Qt a l'équivalent en C++ (`../qt`).

#![warn(clippy::undocumented_unsafe_blocks)]

pub mod bench;
pub mod catalog;
pub mod frame;
pub mod metrics;
pub mod monitors;
pub mod spring;

pub use windows;
