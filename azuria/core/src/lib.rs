//! Cœur d'Azuria : la logique, testable sans Qt ni Windows. Seul `store` touche au disque, par la bibliothèque standard.
//!
//! Règle d'architecture (ADR-0001, §4) : ce crate ne dépend ni de Qt ni de Windows. La CI le vérifie sur une machine
//! sans Qt, à partir de son graphe de dépendances.
#![forbid(unsafe_code)]

pub mod catalog;
pub mod config;
pub mod frame;
pub mod health;
pub mod keys;
pub mod listdiff;
pub mod results;
pub mod session;
pub mod store;
pub mod tasks;
pub mod tokens;

/// Nom affiché du produit.
pub const NAME: &str = "Azuria";

/// Version du produit, la même pour tous les crates de l'espace de travail.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
