//! Un gardien : un petit programme à part, lancé par Azuria, qui dort jusqu'à sa fin.
//!
//! Il reçoit d'Azuria une poignée, pas un numéro de processus : Windows pourrait redonner le numéro à un autre programme.
//! Aucun autre processus n'est ouvert.

use crate::instance::Result;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    DUPLICATE_HANDLE_OPTIONS, DuplicateHandle, ERROR_INVALID_HANDLE, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Security::SECURITY_ATTRIBUTES;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, SetEvent,
    TerminateProcess, WaitForMultipleObjects,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, VK_BACK,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, WM_HOTKEY,
};
use windows::core::Error;

/// Les deux gardiens. Ils font la même chose ; si Azuria et l'un d'eux meurent ensemble, l'autre reste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Tient aussi le raccourci de secours. Enfant d'Azuria.
    Rescue,
    /// Lancé par un intermédiaire déjà fini : arrêter Azuria « et ses enfants » ne l'atteint pas.
    Relief,
}

impl Role {
    const ALL: [(Role, &str); 2] = [(Role::Rescue, "--guard"), (Role::Relief, "--relief")];

    fn argument(self) -> &'static str {
        Role::ALL[usize::from(self == Role::Relief)].1
    }

    pub fn parse(argument: &str) -> Option<Role> {
        Role::ALL.iter().find(|(_, name)| *name == argument).map(|(role, _)| *role)
    }
}

/// Temps laissé à un gardien pour se dire prêt.
const READY: Duration = Duration::from_secs(5);
/// Un gardien remplacé peut mettre un instant à libérer le raccourci.
const HOT_KEY: Duration = Duration::from_secs(2);

/// Ce qu'un gardien reçoit : Azuria à surveiller, et de quoi dire qu'il est prêt. Nombres passés en arguments.
#[derive(Clone, Copy, Debug)]
pub struct Orders {
    pub azuria: usize,
    pub ready: usize,
}

/// Lance un gardien et attend qu'il se dise prêt. Rend de quoi voir sa fin. Un gardien en retard est arrêté.
pub fn launch(program: &Path, role: Role, owner: &str) -> std::result::Result<OwnedHandle, String> {
    let text = |error: Error| error.to_string();
    let inherited = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        bInheritHandle: true.into(),
        ..Default::default()
    };
    // SAFETY: structure à nous ; l'événement créé nous appartient.
    let ready = unsafe { CreateEventW(Some(&inherited), true, false, None).map(|h| owned(h)) }.map_err(text)?;
    let azuria = ourselves().map_err(text)?;
    let mut child = Command::new(program)
        .arg(role.argument())
        .args([number(&azuria), number(&ready), owner.into()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let guard = match role {
        Role::Rescue => OwnedHandle::from(child),
        Role::Relief => relief(&mut child)?,
    };
    let handles = [raw(&ready), raw(&guard)];
    // SAFETY: deux poignées à nous, vivantes pendant l'attente.
    if unsafe { WaitForMultipleObjects(&handles, false, READY.as_millis() as u32) } == WAIT_OBJECT_0 {
        return Ok(guard);
    }
    // SAFETY: notre gardien, lancé ci-dessus ; déjà fini, l'appel échoue sans effet.
    let _ = unsafe { TerminateProcess(raw(&guard), 1) };
    Err("le gardien ne s'est pas dit prêt (raccourci de secours déjà pris ?)".into())
}

/// Le gardien lancé par l'intermédiaire, qui rend son numéro en guise de code de sortie.
fn relief(launcher: &mut Child) -> std::result::Result<OwnedHandle, String> {
    let code = launcher.wait().map_err(|error| error.to_string())?.code().unwrap_or(0);
    if code <= 1 {
        return Err("le second gardien n'a pas pu être lancé".into());
    }
    // SAFETY: poignée neuve, à nous. S'il est déjà fini, son numéro ne sert plus et il ne se dira pas prêt.
    unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, code as u32).map(|h| owned(h)) }
        .map_err(|error| error.to_string())
}

/// Rôle de l'intermédiaire : relance ce programme avec les mêmes ordres, et rend le code par lequel il doit finir.
pub fn detach(orders: Orders, owner: &str) -> i32 {
    let started = std::env::current_exe().and_then(|program| {
        Command::new(program)
            .args(["--watch".into(), orders.azuria.to_string(), orders.ready.to_string(), owner.to_owned()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    started.map_or(1, |child| child.id() as i32)
}

/// Le gardien : se dit prêt, puis dort jusqu'à la fin d'Azuria. Avec `rescue`, il tient Ctrl+Alt+Maj+Retour arrière, qui
/// arrête Azuria même bloquée ; sans ce raccourci, il ne se dit pas prêt.
pub fn wait(orders: Orders, rescue: bool) -> Result<()> {
    let handles = [HANDLE(orders.azuria as *mut _), HANDLE(orders.ready as *mut _)];
    if handles.iter().any(HANDLE::is_invalid) {
        return Err(Error::from(ERROR_INVALID_HANDLE));
    }
    // SAFETY: poignées héritées d'Azuria pour nous, fermées à la fin.
    let [azuria, ready] = handles.map(|handle| unsafe { owned(handle) });
    if rescue {
        hold_hot_key()?;
    }
    // SAFETY: événement à nous.
    unsafe { SetEvent(raw(&ready)) }?;
    drop(ready);
    loop {
        // SAFETY: poignée à nous, vivante pendant l'attente.
        match unsafe { MsgWaitForMultipleObjects(Some(&[raw(&azuria)]), false, INFINITE, QS_ALLINPUT) }.0 {
            0 => return Ok(()),
            1 => {}
            _ => return Err(Error::from_thread()),
        }
        let mut message = MSG::default();
        // SAFETY: messages de ce fil. Il n'a pas de fenêtre : seul le raccourci en dépose.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if message.message == WM_HOTKEY {
                // SAFETY: Azuria, avec le droit reçu d'elle. La suite est la même qu'après un plantage.
                let _ = unsafe { TerminateProcess(raw(&azuria), 3) };
            }
        }
    }
}

fn hold_hot_key() -> Result<()> {
    let begun = Instant::now();
    loop {
        // SAFETY: raccourci déposé dans la file de ce fil. F12 est réservée aux débogueurs, d'où Retour arrière.
        match unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_BACK.0.into()) } {
            Err(_) if begun.elapsed() < HOT_KEY => std::thread::sleep(Duration::from_millis(20)),
            done => return done,
        }
    }
}

/// Une poignée de ce processus, transmise à ses enfants, avec les seuls droits d'attendre sa fin et de l'arrêter.
fn ourselves() -> Result<OwnedHandle> {
    let mut copy = HANDLE::default();
    let rights = (PROCESS_SYNCHRONIZE | PROCESS_TERMINATE).0;
    // SAFETY: pseudo-poignée du processus courant ; la copie nous appartient.
    unsafe {
        let me = GetCurrentProcess();
        DuplicateHandle(me, me, me, &mut copy, rights, true, DUPLICATE_HANDLE_OPTIONS(0))?;
        Ok(owned(copy))
    }
}

/// # Safety
/// `handle` est ouverte et n'appartient à personne d'autre.
unsafe fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: garanti par l'appelant.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

pub(crate) fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

fn number(handle: &OwnedHandle) -> String {
    (handle.as_raw_handle() as usize).to_string()
}
