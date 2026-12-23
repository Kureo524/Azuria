//! La console d'où Azuria est lancé.
//!
//! Azuria est un programme fenêtré : Windows ne le relie pas à la console, et ses messages se perdent.

use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE};

/// Relie le programme à la console de son parent, pour une commande courte qui répond par du texte. Sans effet si la sortie
/// est déjà redirigée, ou s'il n'y a pas de console. À ne pas appeler pour le lancement normal : fermer la console
/// arrêterait Azuria.
pub fn attach() {
    // SAFETY: lecture d'une poignée du processus, sans précondition.
    let redirected = unsafe { GetStdHandle(STD_ERROR_HANDLE) }.is_ok_and(|handle| !handle.0.is_null());
    if !redirected {
        // SAFETY: sans précondition ; l'échec (pas de console) est normal.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}
