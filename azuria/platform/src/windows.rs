//! Les fenêtres visibles des applications : ce qu'il faut pour savoir si un écran est couvert. Lecture seule.

use crate::screens;
use std::cell::RefCell;
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, EnumWindows, FindWindowExW, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, w};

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

/// L'application active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    /// Le programme tel que l'utilisateur le connaît : pour une console, celui qui y tourne.
    pub process: u32,
    /// Elle couvre tout son écran, comme un jeu ou une vidéo. Une fenêtre maximisée ordinaire ne compte pas : ses bordures
    /// invisibles dépassent de l'écran.
    pub fullscreen: bool,
}

pub fn active() -> Option<Active> {
    // SAFETY: lectures d'état, entier et rectangle à nous. Une fenêtre nulle ou disparue laisse 0.
    unsafe {
        let window = GetForegroundWindow();
        let class = class(window);
        // Une application du Store est dans la fenêtre d'un autre programme, `ApplicationFrameHost.exe` : la sienne est dedans.
        let inside = (class == "ApplicationFrameWindow")
            .then(|| FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), None).ok())
            .flatten();
        let (mut process, mut r) = (0, RECT::default());
        GetWindowThreadProcessId(inside.unwrap_or(window), Some(&mut process));
        if process == 0 {
            return None;
        }
        let place = GetWindowRect(window, &mut r).is_ok().then_some((r.left, r.top, r.right, r.bottom));
        let screen = screens::under(window).map(|screen| screen.bounds);
        Some(Active { process, fullscreen: fullscreen(&class, place.zip(screen)) })
    }
}

/// `place` : la fenêtre, puis son écran. Illisible : dans le doute, un jeu.
fn fullscreen(class: &str, place: Option<(Edges, Edges)>) -> bool {
    !SHELL.contains(&class) && place.is_none_or(|(window, screen)| covers(window, screen))
}

/// Gauche, haut, droite, bas.
type Edges = (i32, i32, i32, i32);

/// Cette fenêtre couvre-t-elle l'écran sans dépasser de tous les côtés ?
fn covers(w: Edges, s: Edges) -> bool {
    let beyond = w.0 < s.0 && w.1 < s.1 && w.2 > s.2 && w.3 > s.3;
    !beyond && w.0 <= s.0 && w.1 <= s.1 && w.2 >= s.2 && w.3 >= s.3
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
/// écouter le premier, on n'apprend jamais qu'elle s'agrandit.
fn process(window: HWND) -> u32 {
    let mut id = 0;
    // SAFETY: un entier à nous ; une fenêtre disparue laisse 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    if id != 0 && class(window) == CONSOLE { host(window, id).unwrap_or(id) } else { id }
}

/// Le `conhost.exe` d'une console : celui dont un fil possède la fenêtre. Cherché une fois par console.
fn host(window: HWND, inside: u32) -> Option<u32> {
    thread_local! {
        /// Fenêtre, programme qui y tourne, hôte.
        static KNOWN: RefCell<Vec<(isize, u32, u32)>> = const { RefCell::new(Vec::new()) };
    }
    let key = (window.0 as isize, inside);
    let known = KNOWN.with_borrow(|known| known.iter().find(|(w, p, _)| (*w, *p) == key).map(|(.., host)| *host));
    known.or_else(|| {
        let mut threads = crate::process::threads("conhost.exe").ok()?.into_iter();
        let (host, _) = threads.find(|(_, thread)| owns(*thread, window))?;
        KNOWN.with_borrow_mut(|known| {
            // SAFETY: lecture d'état.
            known.retain(|(w, ..)| *w != key.0 && unsafe { IsWindow(Some(HWND(*w as *mut c_void))) }.as_bool());
            known.push((key.0, key.1, host));
        });
        Some(host)
    })
}

/// Cette fenêtre est-elle à ce fil ?
fn owns(thread: u32, window: HWND) -> bool {
    unsafe extern "system" fn compare(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: `search` est la recherche passée plus bas, vivante et à nous seuls pendant l'énumération, qui est synchrone.
        let (wanted, found) = unsafe { &mut *(search.0 as *mut (HWND, bool)) };
        *found |= window == *wanted;
        (!*found).into()
    }
    let mut search = (window, false);
    // SAFETY: rappel synchrone, qui ne reçoit que la recherche ci-dessus. La réponse ne dit rien : elle est fausse aussi pour
    // un fil sans fenêtre.
    let _ = unsafe { EnumThreadWindows(thread, Some(compare), LPARAM(&raw mut search as isize)) };
    search.1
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
    use super::*;
    use crate::testing::{Other, PLACE, window};
    use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;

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

    /// Toutes les consoles, même invisibles (celles d'une machine de CI) : hôte trouvé, programme annoncé, visible ou non.
    fn consoles() -> Vec<(u32, u32, bool)> {
        unsafe extern "system" fn collect(window: HWND, into: LPARAM) -> BOOL {
            // SAFETY: `into` est le vecteur passé plus bas, vivant pendant l'énumération, qui est synchrone.
            unsafe { (*(into.0 as *mut Vec<HWND>)).push(window) };
            true.into()
        }
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: rappel synchrone, qui ne reçoit que le vecteur ci-dessus.
        let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut all as isize)) };
        let describe = |window: HWND| {
            let mut inside = 0;
            // SAFETY: lectures d'état, un entier à nous.
            let visible = unsafe {
                GetWindowThreadProcessId(window, Some(&mut inside));
                IsWindowVisible(window).as_bool()
            };
            (process(window), inside, visible)
        };
        all.into_iter().filter(|window| class(*window) == CONSOLE).map(describe).collect()
    }

    #[test]
    fn a_console_belongs_to_its_host_not_to_the_program_inside() {
        // Deux à la fois : chacune à la sienne. Leur entrée reste ouverte : sans clavier (CI), elles finiraient aussitôt.
        let open = || {
            let mut host = std::process::Command::new("conhost.exe");
            host.args(["cmd.exe", "/k"]).stdin(std::process::Stdio::piped()).spawn().unwrap()
        };
        let mut hosts = [open(), open()];
        let ids = hosts.each_ref().map(|host| host.id());
        let found = |seen: &[(u32, u32, bool)]| {
            ids.map(|id| seen.iter().filter(|(host, inside, _)| *host == id && *inside != id).count())
        };
        let begun = std::time::Instant::now();
        let mut seen = consoles();
        while found(&seen) != [1, 1] && begun.elapsed() < std::time::Duration::from_secs(20) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            seen = consoles();
        }
        let ended = hosts.each_mut().map(|host| host.try_wait().unwrap());
        for host in &mut hosts {
            let _ = host.kill();
            host.wait().unwrap();
        }
        assert_eq!(found(&seen), [1, 1], "hôtes {ids:?} (finis : {ended:?}), consoles {seen:?}");
    }

    #[test]
    fn a_game_covers_its_screen_but_a_maximized_window_goes_beyond() {
        let screen = (-1920, -533, 0, 547);
        assert!(covers(screen, screen));
        assert!(covers((-1920, -533, 640, 547), screen), "sur deux écrans");
        assert!(!covers((-1928, -541, 8, 555), screen), "maximisée, bordures invisibles");
        assert!(!covers((-1920, -533, 0, 499), screen));
        assert!(fullscreen("UnityWndClass", Some((screen, screen))));
        assert!(!fullscreen("Progman", Some((screen, screen))), "le bureau n'est pas un jeu");
        assert!(!fullscreen("MozillaWindowClass", Some(((0, 0, 9, 9), screen))));
        assert!(fullscreen("MozillaWindowClass", None), "place illisible : dans le doute");
    }

    #[test]
    fn our_own_windows_never_cover_a_screen() {
        let ours = window(w!("STATIC"));
        assert!(super::list().iter().all(|w| w.process != std::process::id()));
        // SAFETY: fenêtre de ce fil, détruite une seule fois.
        unsafe { DestroyWindow(ours) }.unwrap();
    }
}
