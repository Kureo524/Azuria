//! Une seule instance d'Azuria par session Windows.
//!
//! Deux shells en même temps se disputeraient les bords de l'écran et la barre des tâches. Le verrou est un mutex
//! nommé dans l'espace `Local\` : propre à la session, libéré par Windows si le processus meurt.

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE,
};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::core::HSTRING;

pub use windows::core::Error;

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

    /// Le verrou `Local\<name>` est-il tenu ? Ne le crée jamais : un Azuria qui démarre au même instant se croirait en
    /// double.
    pub fn is_held(name: &str) -> Result<bool> {
        let full = HSTRING::from(format!("Local\\{name}"));
        // SAFETY: nom valide pendant l'appel ; la poignée rendue est fermée une seule fois, par `SingleInstance`.
        match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &full) } {
            Ok(handle) => {
                drop(SingleInstance { handle });
                Ok(true)
            }
            Err(error) if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(false),
            // Tenu par un Azuria aux droits plus élevés : il existe, c'est la réponse.
            Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Ok(true),
            Err(error) => Err(error),
        }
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
    use windows::Win32::Security::{
        ACL, ACL_REVISION, InitializeAcl, InitializeSecurityDescriptor, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        SECURITY_DESCRIPTOR, SetSecurityDescriptorDacl,
    };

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

    #[test]
    fn asking_whether_the_lock_is_held_never_takes_it() {
        let name = unique("held");
        assert!(!SingleInstance::is_held(&name).unwrap());
        let first = SingleInstance::acquire(&name).unwrap();
        assert!(matches!(first, Acquired::First(_)), "la question n'a pas créé le verrou");
        assert!(SingleInstance::is_held(&name).unwrap());
        drop(first);
        assert!(!SingleInstance::is_held(&name).unwrap(), "la question n'a pas gardé le verrou");
    }

    #[test]
    fn a_lock_we_may_not_open_is_held() {
        let name = unique("denied");
        // SAFETY: liste d'accès vide et descripteur à nous, vivants pendant l'appel ; poignée fermée par `SingleInstance`.
        let _lock = unsafe {
            let (mut nobody, mut descriptor) = (ACL::default(), SECURITY_DESCRIPTOR::default());
            InitializeAcl(&mut nobody, size_of::<ACL>() as u32, ACL_REVISION).unwrap();
            let into = PSECURITY_DESCRIPTOR((&raw mut descriptor).cast());
            InitializeSecurityDescriptor(into, 1).unwrap();
            SetSecurityDescriptorDacl(into, true, Some(&nobody), false).unwrap();
            let rights = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: into.0,
                bInheritHandle: false.into(),
            };
            let handle = CreateMutexW(Some(&rights), false, &HSTRING::from(format!("Local\\{name}"))).unwrap();
            SingleInstance { handle }
        };
        assert!(SingleInstance::is_held(&name).unwrap());
    }
}
