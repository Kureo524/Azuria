//! Frontière contre les paniques (ADR-0001, §4, règle 2).
//!
//! Une panique qui traverse la frontière Rust → C++ arrête le processus sans rien dire. **Tout** corps Rust appelé par
//! Qt est donc enfermé en entier dans `guard` : invocables, écritures de propriétés, méthodes de modèle, constructeurs
//! qui calculent, fermetures mises dans la file de Qt. Restent dehors les accesseurs produits par CXX-Qt et les
//! constructeurs qui ne font que remplir des champs. Le compilateur ne le vérifie pas : c'est une discipline, relue en
//! revue, et l'autotest du pont provoque une panique à chaque entrée de `LauncherModel` (`faults::strike`).
//!
//! `AssertUnwindSafe` tient à la seconde moitié de la règle, « l'état d'abord, les signaux ensuite » : un appel calcule
//! tout ce qui peut échouer, puis modifie l'objet par des affectations qui ne paniquent pas, et n'émet ses signaux
//! qu'ensuite. Une panique laisse donc l'objet cohérent : ses lignes et sa requête sont celles d'avant l'appel (une
//! recherche en cours peut avoir été annulée).

use crate::faults;
use azuria_core::tasks::panic_text;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

static CAUGHT: AtomicUsize = AtomicUsize::new(0);
static LAST: Mutex<String> = Mutex::new(String::new());

/// Exécute `f`. Une panique est rattrapée, comptée, notée sur la sortie d'erreur, et rendue comme `Err(texte)`, le texte
/// commençant par `entry`.
pub fn guard<T>(entry: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    let body = || {
        faults::strike(entry); // rien dans le produit
        f()
    };
    catch_unwind(AssertUnwindSafe(body)).map_err(|payload| {
        let text = format!("{entry} : {}", panic_text(&*payload));
        CAUGHT.fetch_add(1, SeqCst);
        if let Ok(mut last) = LAST.lock() {
            last.clone_from(&text);
        }
        // Pas `eprintln!` : il panique si la sortie d'erreur est fermée, et plus rien ne nous protégerait ici.
        let _ = writeln!(std::io::stderr(), "azuria: panique rattrapée, {text}");
        text
    })
}

/// Paniques rattrapées depuis le début du processus, et le texte de la dernière.
pub fn caught() -> (usize, String) {
    (CAUGHT.load(SeqCst), LAST.lock().map(|l| l.clone()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::{caught, guard};

    #[test]
    fn a_value_goes_through_and_a_panic_is_counted() {
        assert_eq!(guard("test", || 7), Ok(7));
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {})); // pas de trace dans la sortie des tests
        let before = caught().0;
        let result = guard("entrée", || -> i32 { panic!("boum") });
        std::panic::set_hook(previous);
        assert_eq!(result, Err("entrée : boum".to_owned()));
        assert_eq!(caught(), (before + 1, "entrée : boum".to_owned()));
    }
}
