//! Cœur pur du spike S1-c : catalogue, filtre, sélection, commandes, recherche asynchrone.
//! Ni Qt, ni Windows : tout se teste avec `cargo test -p s1c-core`.
#![forbid(unsafe_code)]

mod catalog;
mod diff;
mod results;
mod search;

pub use catalog::{Catalog, CoreError, Entry, fold};
pub use diff::{Change, diff};
pub use results::Results;
pub use search::{Counters, Outcome, Pool, Token, WORKERS, counters, panic_text, spawn, wait_idle};
