//! Frontière contre les paniques.
//!
//! Une panique qui traverse la frontière Rust → C++ arrête le processus sans rien dire. Toute entrée appelée par Qt
//! passe donc par `guard` (ADR-0001, §4, règle 2). Le compilateur ne le vérifie pas : c'est une discipline, relue en
//! revue. Le lot 1.2 y ajoutera le journal et les contrôles automatiques.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// Exécute `f` ; une panique est rattrapée, signalée sur la sortie d'erreur, et rendue comme `None`.
pub fn guard<T>(entry: &str, f: impl FnOnce() -> T) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => Some(value),
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panique sans message".into());
            eprintln!("azuria: panique rattrapée dans {entry} : {message}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::guard;

    #[test]
    fn a_value_goes_through() {
        assert_eq!(guard("test", || 7), Some(7));
    }

    #[test]
    fn a_panic_becomes_none() {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {})); // pas de trace dans la sortie des tests
        let result = guard("test", || -> i32 { panic!("boum") });
        std::panic::set_hook(previous);
        assert_eq!(result, None);
    }
}
