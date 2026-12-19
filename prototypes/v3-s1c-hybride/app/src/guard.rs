use std::panic::{AssertUnwindSafe, catch_unwind};

/// Frontière entre Qt et Rust. Sans elle, cxx arrête le processus sur une panique. Tout code Rust appelé par Qt
/// (commande, propriété, méthode du modèle, fermeture mise en file) passe par ici.
///
/// `AssertUnwindSafe` est justifié par une règle : le code gardé calcule d'abord, puis modifie l'objet par des
/// affectations qui ne peuvent pas paniquer. L'état reste donc celui d'avant l'appel.
pub fn guard<T>(what: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|panic| {
        let text = format!("{what} : {}", s1c_core::panic_text(&*panic));
        eprintln!("panique rattrapée, {text}");
        text
    })
}
