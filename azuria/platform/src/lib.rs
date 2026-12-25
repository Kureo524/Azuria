//! Couche Windows d'Azuria.
//!
//! Règle d'architecture (ADR-0001, §4) : ce crate ne connaît pas Qt. Il n'injecte rien dans un autre processus et ne
//! charge aucun pilote (règles Vanguard, `CLAUDE.md`).

pub mod console;
pub mod desktop;
pub mod dpi;
pub mod env;
pub mod folders;
pub mod guard;
pub mod instance;
pub mod keys;
pub mod overlay;
pub mod process;
pub mod screens;
pub mod session;
pub mod taskbar;
#[cfg(test)]
mod testing;
pub mod windows;
