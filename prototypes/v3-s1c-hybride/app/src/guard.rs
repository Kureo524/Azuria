use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Frontière entre Qt et Rust. Sans elle, cxx arrête le processus sur une panique. **Tout** corps Rust appelé par Qt y est
/// enfermé en entier : commandes, propriétés, méthodes du modèle, constructeurs, fermetures mises en file. Restent hors
/// de `guard` les accesseurs produits par CXX-Qt (une lecture de champ, sans code à nous).
///
/// `AssertUnwindSafe` tient à une règle : calculer d'abord, puis modifier l'objet par des affectations qui ne peuvent pas
/// paniquer. L'état reste donc celui d'avant l'appel.
pub fn guard<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|panic| {
        let text = format!("{what} : {}", s1c_core::panic_text(&*panic));
        // Pas `eprintln!` : il panique si la sortie d'erreur est fermée, et plus rien ne nous protégerait ici.
        let _ = writeln!(std::io::stderr(), "panique rattrapée, {text}");
        text
    })
}
