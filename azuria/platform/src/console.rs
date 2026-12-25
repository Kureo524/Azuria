//! La console d'où Azuria est lancé.
//!
//! Azuria est un programme fenêtré : Windows ne le relie pas à la console, et ses messages se perdent.

use windows::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_SETFOREGROUND, MessageBoxW};
use windows::core::HSTRING;

/// Dit quelque chose à l'utilisateur : dans la console ou le fichier où va la sortie d'erreur, sinon dans une boîte de message.
/// Après [`attach`].
pub fn tell(title: &str, text: &str) {
    // SAFETY: lecture d'une poignée du processus, sans précondition.
    if unsafe { GetStdHandle(STD_ERROR_HANDLE) }.is_ok_and(|handle| !handle.0.is_null()) {
        eprintln!("{title} : {text}");
        return;
    }
    // SAFETY: textes vivants pendant l'appel, qui attend que l'utilisateur réponde.
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), MB_ICONWARNING | MB_SETFOREGROUND) };
}

/// Relie le programme à la console de son parent, pour une commande courte qui répond par du texte. Une sortie redirigée
/// (`> fichier`, `| findstr`) le reste. Sans effet s'il n'y a pas de console. À ne pas appeler pour ce qui dure, dont le
/// lancement normal : fermer la console l'arrêterait.
pub fn attach() {
    let redirected = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|which| {
        // SAFETY: lecture d'une poignée du processus, sans précondition.
        let handle = unsafe { GetStdHandle(which) }.ok().filter(|handle| !handle.0.is_null());
        (which, handle)
    });
    if redirected.iter().all(|(_, handle)| handle.is_some()) {
        return;
    }
    // SAFETY: sans précondition ; l'échec (pas de console) est normal.
    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
        return;
    }
    // AttachConsole remplace toutes les sorties par la console, même celles qui étaient redirigées.
    for (which, handle) in redirected {
        if let Some(handle) = handle {
            // SAFETY: poignée reçue du parent, ouverte pour toute la vie du processus.
            let _ = unsafe { SetStdHandle(which, handle) };
        }
    }
}
