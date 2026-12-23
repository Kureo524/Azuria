//! Dossiers de l'utilisateur.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};

/// Le dossier des réglages d'Azuria, `%APPDATA%\Azuria`. Demandé à Windows, pas à l'environnement : l'utilisateur a pu
/// le déplacer. Le dossier n'est pas créé.
pub fn settings() -> windows::core::Result<PathBuf> {
    // SAFETY: identifiant statique, utilisateur courant ; la chaîne rendue nous appartient.
    let text = unsafe { SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KNOWN_FOLDER_FLAG::default(), None) }?;
    // SAFETY: chaîne UTF-16 terminée par zéro, valide jusqu'à sa libération, juste après.
    let path = PathBuf::from(OsString::from_wide(unsafe { text.as_wide() }));
    // SAFETY: chaîne allouée par SHGetKnownFolderPath, libérée une seule fois.
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    Ok(path.join("Azuria"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_settings_folder_is_ours_and_absolute() {
        let path = super::settings().unwrap();
        assert!(path.is_absolute() && path.ends_with("Azuria"));
        assert!(path.parent().unwrap().is_dir());
    }
}
