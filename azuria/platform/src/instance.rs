//! Une seule instance d'Azuria par session Windows.
//!
//! Deux shells en même temps se disputeraient les bords de l'écran et la barre des tâches. Le verrou est un mutex
//! nommé dans l'espace `Local\` : propre à la session, libéré par Windows si le processus meurt.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// Résultat d'un appel à Windows (erreur avec son message système).
pub type Result<T> = windows::core::Result<T>;

/// Nom du verrou de l'application livrée.
pub const APP_LOCK: &str = "Azuria.Shell.SingleInstance";

/// Verrou tenu tant que la valeur vit.
#[derive(Debug)]
pub struct SingleInstance {
    handle: HANDLE,
}

/// Résultat d'une tentative de prise du verrou.
#[derive(Debug)]
pub enum Acquired {
    /// Le verrou est à nous.
    First(SingleInstance),
    /// Une autre instance le tient déjà.
    AlreadyRunning,
}

impl SingleInstance {
    /// Prend le verrou `Local\<name>`. Une erreur de Windows est remontée, jamais confondue avec « déjà lancé ».
    pub fn acquire(name: &str) -> Result<Acquired> {
        let full = HSTRING::from(format!("Local\\{name}"));
        // SAFETY: pas d'attributs de sécurité (héritage refusé), nom valide pendant l'appel.
        let handle = unsafe { CreateMutexW(None, false, &full) }?;
        // CreateMutexW réussit aussi quand le mutex existe déjà : seul GetLastError le dit, juste après l'appel.
        // SAFETY: lecture de l'erreur du fil courant, sans précondition.
        let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let instance = SingleInstance { handle };
        if already {
            drop(instance); // ferme notre poignée : le verrou reste à l'autre instance
            return Ok(Acquired::AlreadyRunning);
        }
        Ok(Acquired::First(instance))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: poignée obtenue de CreateMutexW, fermée une seule fois.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique(tag: &str) -> String {
        format!("Azuria.Test.{tag}.{}", std::process::id())
    }

    #[test]
    fn the_second_attempt_sees_the_first() {
        let name = unique("second");
        let first = SingleInstance::acquire(&name).unwrap();
        assert!(matches!(first, Acquired::First(_)));
        assert!(matches!(SingleInstance::acquire(&name).unwrap(), Acquired::AlreadyRunning));
    }

    #[test]
    fn the_lock_is_free_again_once_released() {
        let name = unique("released");
        let first = SingleInstance::acquire(&name).unwrap();
        drop(first);
        assert!(matches!(SingleInstance::acquire(&name).unwrap(), Acquired::First(_)));
    }

    #[test]
    fn a_refused_attempt_does_not_keep_the_lock_alive() {
        let name = unique("refused");
        let first = SingleInstance::acquire(&name).unwrap();
        assert!(matches!(SingleInstance::acquire(&name).unwrap(), Acquired::AlreadyRunning));
        drop(first);
        // Si la tentative refusée avait gardé sa poignée, le mutex existerait encore.
        assert!(matches!(SingleInstance::acquire(&name).unwrap(), Acquired::First(_)));
    }
}
