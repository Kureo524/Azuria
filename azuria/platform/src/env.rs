//! Variables d'environnement vues par les bibliothèques C/C++ du processus (Qt compris).
//!
//! `std::env::set_var` passe par `SetEnvironmentVariableW` : le bloc d'environnement de Windows change, mais pas la
//! copie que la bibliothèque C (UCRT) a faite au démarrage, et c'est elle que Qt lit. Constaté en recette le
//! 22 décembre 2026 : `QT_FORCE_STDERR_LOGGING` posé par `set_var` restait sans effet. `_wputenv_s` met à jour les deux.
//! L'UCRT est partagée (liaison dynamique de Rust et de Qt), donc Qt voit la nouvelle valeur.

use std::os::windows::ffi::OsStrExt;

unsafe extern "C" {
    /// UCRT : `errno_t _wputenv_s(const wchar_t *name, const wchar_t *value)`.
    fn _wputenv_s(name: *const u16, value: *const u16) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text).encode_wide().chain(std::iter::once(0)).collect()
}

/// Pose `name=value` pour la bibliothèque C et pour Windows. À appeler avant de créer les fils et avant Qt.
/// Renvoie le code d'erreur de l'UCRT en cas d'échec (nom vide ou contenant `=`, par exemple).
pub fn set_for_native_libraries(name: &str, value: &str) -> Result<(), i32> {
    if name.is_empty() || name.contains('=') || name.contains('\0') || value.contains('\0') {
        return Err(22); // EINVAL
    }
    let (name, value) = (wide(name), wide(value));
    // SAFETY: deux chaînes UTF-16 terminées par zéro, valides pendant l'appel ; l'UCRT les copie.
    match unsafe { _wputenv_s(name.as_ptr(), value.as_ptr()) } {
        0 => Ok(()),
        error => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::set_for_native_libraries;

    unsafe extern "C" {
        fn _wgetenv(name: *const u16) -> *const u16;
    }

    /// Lit la variable comme la lit une bibliothèque C (copie de l'UCRT).
    fn crt_value(name: &str) -> Option<String> {
        let name = super::wide(name);
        // SAFETY: nom terminé par zéro ; le pointeur rendu reste valide tant qu'on ne modifie pas l'environnement.
        let ptr = unsafe { _wgetenv(name.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        // SAFETY: chaîne UTF-16 terminée par zéro, possédée par l'UCRT.
        let len = (0..).take_while(|&i| unsafe { *ptr.add(i) } != 0).count();
        // SAFETY: `len` éléments lisibles, comptés juste au-dessus.
        Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }))
    }

    #[test]
    fn the_c_library_sees_the_value() {
        let name = format!("AZURIA_TEST_ENV_{}", std::process::id());
        assert_eq!(crt_value(&name), None);
        set_for_native_libraries(&name, "1").unwrap();
        assert_eq!(crt_value(&name).as_deref(), Some("1"));
        assert_eq!(std::env::var(&name).as_deref(), Ok("1"), "Windows doit voir la même valeur");
    }

    #[test]
    fn invalid_names_are_refused() {
        assert!(set_for_native_libraries("", "1").is_err());
        assert!(set_for_native_libraries("A=B", "1").is_err());
    }
}
