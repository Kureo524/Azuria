//! Les fenêtres visibles des applications : ce qu'il faut pour savoir si un écran est couvert. Lecture seule.

use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

/// Le bureau, les barres des tâches et les vues de l'Explorateur (Alt+Tab, vue des tâches) couvrent l'écran sans être
/// des applications.
const SHELL: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
];

/// Une fenêtre d'application visible : bords (gauche, haut, droite, bas), maximisée ou non, processus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub bounds: (i32, i32, i32, i32),
    pub maximized: bool,
    pub process: u32,
}

/// Les fenêtres d'application visibles, de la plus haute à la plus basse. Ni les nôtres, ni les superpositions que la
/// souris traverse, ni les fenêtres d'un autre bureau virtuel.
pub fn list() -> Vec<Window> {
    unsafe extern "system" fn collect(window: HWND, into: LPARAM) -> BOOL {
        // SAFETY: `into` est le vecteur passé plus bas, vivant et à nous seuls pendant l'énumération, qui est synchrone.
        unsafe { (*(into.0 as *mut Vec<Window>)).extend(describe(window)) };
        true.into()
    }
    let mut found = Vec::new();
    // SAFETY: rappel synchrone, qui ne reçoit que le vecteur ci-dessus. Il ne s'arrête jamais avant la fin.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut found as isize)) };
    found
}

/// Le processus de la fenêtre active.
pub fn active_process() -> Option<u32> {
    // SAFETY: lecture sans précondition ; une fenêtre nulle ou disparue donne 0.
    Some(process(unsafe { GetForegroundWindow() })).filter(|p| *p != 0)
}

/// Les barres des tâches de Windows : la principale, et celles des autres écrans.
pub(crate) const TASKBARS: &[&str] = &["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub(crate) fn is_taskbar(window: HWND) -> bool {
    TASKBARS.contains(&class(window).as_str())
}

pub(crate) fn class(window: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: tampon à nous ; une fenêtre disparue donne un nom vide.
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..length])
}

/// Le processus qui possède vraiment cette fenêtre, celui au nom duquel Windows annonce ses mouvements. 0 si elle a disparu.
///
/// Pour une console (PowerShell, cmd), Windows répond le programme qui y tourne, alors que la fenêtre est à `conhost.exe` : à
/// écouter le premier, on n'apprend jamais qu'elle s'agrandit. Sa fenêtre de saisie, elle, dit vrai.
fn process(window: HWND) -> u32 {
    let of = |window| {
        let mut id = 0;
        // SAFETY: un entier à nous ; une fenêtre disparue laisse 0.
        unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
        id
    };
    if class(window) == CONSOLE {
        // SAFETY: lecture d'état ; sans fenêtre de saisie, la réponse est nulle.
        let real = of(unsafe { ImmGetDefaultIMEWnd(window) });
        if real != 0 {
            return real;
        }
    }
    of(window)
}

const CONSOLE: &str = "ConsoleWindowClass";

fn describe(window: HWND) -> Option<Window> {
    // SAFETY: lectures d'état. Une fenêtre détruite entre-temps fait échouer l'appel, sans autre effet.
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return None;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE).0 != 0 {
            return None;
        }
        let owner = process(window);
        let mut r = RECT::default();
        if owner == std::process::id() || GetWindowRect(window, &mut r).is_err() {
            return None;
        }
        if SHELL.contains(&class(window).as_str()) {
            return None;
        }
        let mut cloaked = 0u32;
        let into = (&raw mut cloaked).cast::<c_void>();
        let read = DwmGetWindowAttribute(window, DWMWA_CLOAKED, into, size_of::<u32>() as u32);
        if read.is_ok() && cloaked != 0 {
            return None;
        }
        Some(Window {
            bounds: (r.left, r.top, r.right, r.bottom),
            maximized: IsZoomed(window).as_bool(),
            process: owner,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Other, PLACE, window};
    use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
    use windows::core::w;

    #[test]
    fn the_windows_of_other_programs_are_listed_but_not_those_of_the_shell() {
        let mut other = Other::launch(&std::env::current_exe().unwrap());
        let process = other.id();
        let theirs = || super::list().into_iter().filter(|w| w.process == process).collect::<Vec<_>>();
        assert_eq!(theirs(), []);
        other.ask("window");
        let expected = [super::Window { bounds: PLACE, maximized: false, process }];
        assert_eq!(theirs(), expected);
        other.ask("shell window");
        assert_eq!(theirs(), expected, "une fenêtre du bureau de l'Explorateur ne couvre rien");

        other.ask("maximized");
        assert_eq!(theirs(), [super::Window { maximized: true, ..expected[0] }]);
        other.ask("maximized");
        // Le même ordre une seconde fois revient à l'état d'avant.
        other.ask("mouse through");
        assert_eq!(theirs(), [], "une superposition que la souris traverse");
        other.ask("mouse through");
        assert_eq!(theirs(), expected);
        other.ask("cloak");
        assert_eq!(theirs(), [], "sur un autre bureau virtuel");
        other.ask("uncloak");
        assert_eq!(theirs(), expected);
        other.ask("minimized");
        assert_eq!(theirs(), [], "réduite");
    }

    #[test]
    fn a_console_belongs_to_its_host_not_to_the_program_inside() {
        let mut host = std::process::Command::new("conhost.exe").args(["cmd.exe", "/k"]).spawn().unwrap();
        let begun = std::time::Instant::now();
        let mut seen = false;
        while !seen && begun.elapsed() < std::time::Duration::from_secs(20) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            seen = super::list().iter().any(|w| w.process == host.id());
        }
        host.kill().unwrap();
        host.wait().unwrap();
        assert!(seen, "sa fenêtre est attribuée à un autre programme");
    }

    #[test]
    fn our_own_windows_never_cover_a_screen() {
        let ours = window(w!("STATIC"));
        assert!(super::list().iter().all(|w| w.process != std::process::id()));
        // SAFETY: fenêtre de ce fil, détruite une seule fois.
        unsafe { DestroyWindow(ours) }.unwrap();
    }
}
