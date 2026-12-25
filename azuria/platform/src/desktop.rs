//! Ce qui change sur le bureau : les écrans, et les fenêtres qui pourraient couvrir le cadre.
//!
//! Tout vient d'événements de Windows : le fil dort entre deux, il n'y a ni horloge ni surveillance répétée. Les événements
//! des autres programmes arrivent dans notre propre processus (`WINEVENT_OUTOFCONTEXT`) : rien n'est chargé chez eux.

use crate::instance::SingleInstance;
use crate::process;
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, ERROR_INVALID_WINDOW_HANDLE, ERROR_TIMEOUT, HWND, LPARAM, LRESULT,
    WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, FindWindowW, GA_PARENT, GetAncestor,
    GetDesktopWindow, GetMessageW, GetWindowThreadProcessId, KillTimer, MSG, OBJID_WINDOW, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetTimer, WINDOW_EX_STYLE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
    WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_POPUP,
};
use windows::core::{Error, HRESULT, PCWSTR, Result, w};

/// Ce qu'il faut relire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Écran branché, débranché, déplacé, ou changé d'échelle ou de taille.
    Screens,
    /// Une fenêtre a pu couvrir ou découvrir un écran.
    Windows,
}

const CLASS: PCWSTR = w!("Azuria.Overlay");
/// Titre de la fenêtre cachée qui reçoit les annonces de Windows et l'ordre d'arrêt.
const TITLE: PCWSTR = w!("Azuria.Desktop");

/// Minuteries à un coup, armées par un événement. Une rafale (fenêtre qu'on déplace) donne une lecture par délai.
const WINDOWS: usize = 1;
const SCREENS: usize = 2;
const SETTLED: usize = 3;
const WINDOWS_DELAY: u32 = 30;
/// Windows annonce un changement d'écran en plusieurs fois, et déplace les fenêtres après : relecture une fois calmé.
const SETTLED_DELAY: u32 = 400;

thread_local! {
    /// Fenêtre d'annonces de ce fil, nulle hors de [`run`].
    static SINK: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static WINDOWS_DUE: Cell<bool> = const { Cell::new(false) };
}

/// Les programmes suivis de près : ceux dont une fenêtre est active ou couvre un écran.
#[derive(Default)]
pub struct Watcher {
    global: Vec<Hook>,
    followed: Vec<(u32, [Hook; 2])>,
}

impl Watcher {
    /// Suit les fenêtres de ces processus, et seulement eux. Suivis partout, les déplacements arriveraient à chaque
    /// mouvement de souris. Rend vrai si l'un d'eux n'était pas encore suivi : ce qu'il a fait juste avant n'a pas été annoncé.
    pub fn follow(&mut self, processes: &[u32]) -> bool {
        self.followed.retain(|(process, _)| processes.contains(process));
        let before = self.followed.len();
        for process in processes {
            if self.followed.iter().all(|(known, _)| known != process) {
                let hooks = [
                    Hook::new(EVENT_OBJECT_DESTROY, EVENT_OBJECT_LOCATIONCHANGE, *process),
                    Hook::new(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, *process),
                ];
                self.followed.push((*process, hooks));
            }
        }
        self.followed.len() > before
    }
}

struct Hook(HWINEVENTHOOK);

impl Hook {
    fn new(first: u32, last: u32, process: u32) -> Hook {
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        // SAFETY: rappel hors contexte, appelé sur ce fil par sa boucle de messages, donc jamais après `drop`.
        Hook(unsafe { SetWinEventHook(first, last, None, Some(changed), process, 0, flags) })
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: abonnement pris sur ce fil ; un abonnement refusé est nul, et l'appel échoue sans effet.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

unsafe extern "system" fn changed(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    let useful = matches!(
        event,
        EVENT_SYSTEM_FOREGROUND
            | EVENT_SYSTEM_MINIMIZESTART
            | EVENT_SYSTEM_MINIMIZEEND
            | EVENT_OBJECT_DESTROY
            | EVENT_OBJECT_SHOW
            | EVENT_OBJECT_HIDE
            | EVENT_OBJECT_LOCATIONCHANGE
            | EVENT_OBJECT_CLOAKED
            | EVENT_OBJECT_UNCLOAKED
    );
    if !useful || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || WINDOWS_DUE.get() {
        return;
    }
    // SAFETY: lectures d'état ; une fenêtre déjà détruite n'a plus de parent et reste intéressante.
    let parent = unsafe { GetAncestor(window, GA_PARENT) };
    // SAFETY: lecture sans précondition.
    if parent.is_invalid() || parent == unsafe { GetDesktopWindow() } {
        WINDOWS_DUE.set(true);
        arm(WINDOWS, WINDOWS_DELAY);
    }
}

fn arm(timer: usize, delay: u32) {
    let sink = SINK.get();
    if !sink.is_invalid() {
        // SAFETY: fenêtre de ce fil ; la même minuterie réarmée repart de zéro.
        unsafe { SetTimer(Some(sink), timer, delay, None) };
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        // Les bandes reçoivent aussi ces annonces : l'échelle d'un écran secondaire n'est dite qu'aux fenêtres qui y sont.
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            arm(SCREENS, 0);
            arm(SETTLED, SETTLED_DELAY);
        }
        WM_DESTROY if window == SINK.get() => {
            SINK.set(HWND::default());
            // SAFETY: arrête la boucle de ce fil.
            unsafe { PostQuitMessage(0) };
        }
        // Une bande ne se ferme pas seule : seul l'arrêt d'Azuria la détruit.
        WM_CLOSE if window != SINK.get() => return LRESULT(0),
        _ => {}
    }
    // SAFETY: traitement par défaut des arguments reçus de Windows.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Classe commune aux fenêtres d'Azuria faites sans Qt, enregistrée au premier appel.
pub(crate) fn class() -> Result<PCWSTR> {
    static CLASS_ATOM: std::sync::OnceLock<std::result::Result<(), HRESULT>> = std::sync::OnceLock::new();
    let registered = CLASS_ATOM.get_or_init(|| {
        // SAFETY: structure complète, nom statique, procédure valable tant que le programme vit.
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(None).map_err(|e| e.code())?.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassExW(&class) == 0 { Err(Error::from_thread().code()) } else { Ok(()) }
        }
    });
    registered.map(|()| CLASS).map_err(Error::from)
}

/// Appelle `on` une fois pour les écrans, puis à chaque changement, jusqu'à [`Stop::stop`] ou [`quit_running`]. `ready`
/// reçoit de quoi arrêter, avant le premier appel.
pub fn run(ready: impl FnOnce(Stop), mut on: impl FnMut(Event, &mut Watcher)) -> Result<()> {
    // SAFETY: ne touche que ce fil, qui ne sert qu'à cette boucle ; remis en place à la fin.
    let before = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let done = watch(ready, &mut on);
    // SAFETY: contexte rendu par le premier appel.
    unsafe { SetThreadDpiAwarenessContext(before) };
    done
}

fn watch(ready: impl FnOnce(Stop), on: &mut impl FnMut(Event, &mut Watcher)) -> Result<()> {
    // Fenêtre ordinaire jamais montrée : une fenêtre « à messages seuls » ne reçoit pas les annonces d'écran.
    // SAFETY: classe enregistrée, aucune donnée passée à la fenêtre.
    let sink =
        unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), class()?, TITLE, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }?;
    SINK.set(sink);
    WINDOWS_DUE.set(false);
    let _closing = Closing(sink);
    let mut watcher = Watcher {
        global: vec![
            Hook::new(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
            Hook::new(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0),
        ],
        followed: Vec::new(),
    };
    if watcher.global.iter().any(|hook| hook.0.is_invalid()) {
        return Err(Error::from_thread());
    }
    ready(Stop(sink.0 as isize));
    on(Event::Screens, &mut watcher);

    let mut message = MSG::default();
    loop {
        // SAFETY: message à nous, tous ceux de ce fil.
        match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
            0 => return Ok(()),
            -1 => return Err(Error::from_thread()),
            _ => {}
        }
        if message.message == WM_TIMER && message.hwnd == sink {
            // SAFETY: minuterie de notre fenêtre : un seul coup.
            let _ = unsafe { KillTimer(Some(sink), message.wParam.0) };
            if message.wParam.0 == WINDOWS {
                WINDOWS_DUE.set(false);
                on(Event::Windows, &mut watcher);
            } else {
                on(Event::Screens, &mut watcher);
            }
            continue;
        }
        // SAFETY: message reçu ci-dessus.
        unsafe { DispatchMessageW(&message) };
    }
}

/// Détruit la fenêtre d'annonces si la boucle s'arrête sans elle (erreur ou panique).
struct Closing(HWND);

impl Drop for Closing {
    fn drop(&mut self) {
        if SINK.get() == self.0 {
            SINK.set(HWND::default());
            // SAFETY: fenêtre de ce fil, encore vivante : `SINK` est vidé à sa destruction.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }
}

/// De quoi arrêter [`run`] depuis un autre fil.
#[derive(Clone, Copy, Debug)]
pub struct Stop(isize);

impl Stop {
    pub fn stop(self) {
        // SAFETY: un message déposé ; si la fenêtre n'existe plus, l'appel échoue sans effet.
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// Résultat de [`quit_running`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quit {
    NotRunning,
    /// Fini, ou son verrou rendu : la fin du processus suit de peu, et Azuria peut être relancé.
    Done,
    /// Encore là après le délai : l'ordre n'a pas suffi, ou sa fenêtre n'est jamais venue le recevoir.
    StillRunning,
}

/// Entre deux recherches de la fenêtre d'annonces d'un Azuria qui démarre ou qui finit.
const RETRY: Duration = Duration::from_millis(10);
/// Un Azuria lancé depuis moins longtemps peut n'avoir pas encore pris son verrou : Windows charge Qt avant sa première
/// ligne (11 ms d'habitude, plus de 100 ms parfois, davantage après un démarrage du PC).
const LOADING: Duration = Duration::from_secs(5);

/// Demande à l'Azuria de cette session de se fermer, et attend sa fin. `lock` est son verrou d'instance.
pub fn quit_running(lock: &str, within: Duration) -> Result<Quit> {
    quit_titled(TITLE, within, || SingleInstance::is_held(lock), process::twin_lead)
}

/// Azuria tient son verrou bien avant d'avoir sa fenêtre d'annonces (Qt se charge entre les deux), et le garde un peu après
/// l'avoir perdue. Verrou tenu sans fenêtre : il démarre ou il finit, on attend l'un ou l'autre. `held` : son verrou est-il
/// tenu ? `twin_lead` : voir [`process::twin_lead`].
fn quit_titled(
    title: PCWSTR,
    within: Duration,
    mut held: impl FnMut() -> Result<bool>,
    twin_lead: impl Fn() -> Result<Option<Duration>>,
) -> Result<Quit> {
    let begun = Instant::now();
    let deadline = begun + within;
    let mut seen = false;
    loop {
        // SAFETY: noms vivants pendant l'appel.
        if let Ok(sink) = unsafe { FindWindowW(CLASS, title) }
            && let Some(ended) = close(sink, deadline)?
        {
            return Ok(if ended { Quit::Done } else { Quit::StillRunning });
        }
        if held()? {
            seen = true;
        } else if seen {
            return Ok(Quit::Done);
        } else if !twin_lead()?.is_some_and(|lead| lead + begun.elapsed() < LOADING) {
            return Ok(Quit::NotRunning);
        }
        if Instant::now() >= deadline {
            return Ok(Quit::StillRunning);
        }
        std::thread::sleep(RETRY);
    }
}

/// Ferme le programme de cette fenêtre : fini avant l'échéance ou non. `None` si la fenêtre a disparu entre-temps.
fn close(sink: HWND, deadline: Instant) -> Result<Option<bool>> {
    let gone = |error: &Error| {
        [ERROR_INVALID_PARAMETER, ERROR_INVALID_WINDOW_HANDLE].iter().any(|code| error.code() == code.to_hresult())
    };
    // SAFETY: entier et poignée à nous, poignée fermée une seule fois.
    unsafe {
        let mut id = 0;
        if GetWindowThreadProcessId(sink, Some(&mut id)) == 0 {
            return Ok(None);
        }
        let process = match OpenProcess(PROCESS_SYNCHRONIZE, false, id) {
            Ok(process) => process,
            Err(error) if gone(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        let ended = match PostMessageW(Some(sink), WM_CLOSE, WPARAM(0), LPARAM(0)) {
            Ok(()) => {
                let left = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
                Ok(Some(WaitForSingleObject(process, left) == WAIT_OBJECT_0))
            }
            Err(error) if gone(&error) => Ok(None),
            Err(error) => Err(error),
        };
        let _ = CloseHandle(process);
        ended
    }
}

/// Arrête l'Azuria de cette session sans rien lui demander : elle est bloquée. À tenter après [`quit_running`].
pub fn end_running(within: Duration) -> Result<()> {
    // SAFETY: noms statiques.
    let Ok(sink) = (unsafe { FindWindowW(CLASS, TITLE) }) else { return Ok(()) };
    end(sink, within)
}

fn end(sink: HWND, within: Duration) -> Result<()> {
    // SAFETY: entier et poignée à nous, poignée fermée une seule fois. La fenêtre est de notre classe : c'est un Azuria.
    unsafe {
        let mut id = 0;
        if GetWindowThreadProcessId(sink, Some(&mut id)) == 0 {
            return Ok(());
        }
        let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, id)?;
        let ended =
            TerminateProcess(process, 3).and_then(|()| match WaitForSingleObject(process, within.as_millis() as u32) {
                WAIT_OBJECT_0 => Ok(()),
                _ => Err(Error::from(ERROR_TIMEOUT)),
            });
        let _ = CloseHandle(process);
        ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Other;
    use std::sync::mpsc::channel;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, SendMessageW, SetWindowTextW};
    use windows::core::HSTRING;

    #[test]
    fn the_watch_reads_the_screens_reacts_to_an_announce_and_stops() {
        let (stops, stop) = channel();
        let (events, seen) = channel();
        let thread = std::thread::spawn(move || {
            run(
                move |stop| stops.send(stop).unwrap(),
                move |event, watcher| {
                    watcher.follow(&[std::process::id()]);
                    watcher.follow(&[]);
                    assert!(watcher.followed.is_empty());
                    events.send(event).unwrap();
                },
            )
        });
        let wait = Duration::from_secs(10);
        let stop = stop.recv_timeout(wait).unwrap();
        assert_eq!(seen.recv_timeout(wait).unwrap(), Event::Screens);
        // Windows ne transmet pas un changement d'échelle sans la place qu'il propose à la fenêtre.
        let place = RECT::default();
        let proposed = LPARAM(&raw const place as isize);
        for (announce, with) in [(WM_DISPLAYCHANGE, None), (WM_DPICHANGED, Some(proposed)), (WM_SETTINGCHANGE, None)] {
            // SAFETY: annonce envoyée à notre propre fenêtre ; le rectangle vit jusqu'à la fin de l'appel.
            unsafe { SendMessageW(HWND(stop.0 as *mut _), announce, None, with) };
            // Tout de suite, puis une fois Windows calmé. Le bureau peut glisser un événement de fenêtre entre les deux.
            let mut screens = 0;
            while screens < 2 {
                screens += usize::from(seen.recv_timeout(wait).unwrap() == Event::Screens);
            }
        }
        stop.stop();
        thread.join().unwrap().unwrap();
        stop.stop(); // sans effet une fois arrêté
    }

    #[test]
    fn the_moves_of_a_followed_program_are_announced() {
        let mut other = Other::launch(&std::env::current_exe().unwrap());
        other.ask("window");
        let process = other.id();
        let (stops, stop) = channel();
        let (events, seen) = channel();
        let thread = std::thread::spawn(move || {
            run(
                move |stop| stops.send(stop).unwrap(),
                move |event, watcher| events.send((event, watcher.follow(&[process]))).unwrap(),
            )
        });
        let wait = Duration::from_secs(10);
        let stop = stop.recv_timeout(wait).unwrap();
        assert_eq!(seen.recv_timeout(wait).unwrap(), (Event::Screens, true), "suivi depuis cet instant");
        for order in ["move", "cloak", "uncloak"] {
            // Le bureau se calme : plus long que la relecture des écrans, qui suit une annonce de Windows.
            while seen.recv_timeout(Duration::from_millis(u64::from(SETTLED_DELAY) + 200)).is_ok() {}
            other.ask(order);
            assert_eq!(seen.recv_timeout(wait).unwrap(), (Event::Windows, false), "{order} : déjà suivi");
        }
        stop.stop();
        thread.join().unwrap().unwrap();
    }

    /// Réponses successives ; la dernière se répète.
    fn answers(list: &[bool]) -> impl FnMut() -> Result<bool> {
        let mut left = list.iter().copied().peekable();
        move || {
            let now = *left.peek().unwrap();
            if left.len() > 1 {
                left.next();
            }
            Ok(now)
        }
    }

    const LONG: Duration = Duration::from_secs(10);
    const NOBODY: PCWSTR = w!("Azuria.Test.Nobody");

    /// Le défaut trouvé par la recette : `--quit` pendant le démarrage répondait « aucun Azuria ».
    #[test]
    fn quitting_waits_for_an_azuria_that_is_still_starting() {
        // Un nom par processus : la recherche porte sur toute la session, une autre série de tests s'y trouve peut-être.
        let name = HSTRING::from(format!("Azuria.Test.Starting.{}", std::process::id()));
        let title = PCWSTR(name.as_ptr());
        let (style, class) = (WINDOW_EX_STYLE(0), class().unwrap());
        // SAFETY: classe enregistrée, aucune donnée passée à la fenêtre, jamais montrée.
        let sink =
            unsafe { CreateWindowExW(style, class, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap();
        // Elle ne prend son nom, et ne peut donc être trouvée, qu'après la première question sur le verrou.
        let held = || {
            // SAFETY: fenêtre de ce fil, nom vivant pendant l'appel.
            unsafe { SetWindowTextW(sink, title) }.unwrap();
            Ok(true)
        };
        // Le programme visé est celui des tests : il ne finit pas.
        assert_eq!(quit_titled(title, Duration::from_secs(2), held, || Ok(None)).unwrap(), Quit::StillRunning);
        // SAFETY: fenêtre de ce fil, message à nous.
        unsafe {
            let received = PeekMessageW(&mut MSG::default(), Some(sink), WM_CLOSE, WM_CLOSE, PM_REMOVE);
            assert!(received.as_bool(), "l'ordre arrive dès que la fenêtre existe");
            DestroyWindow(sink).unwrap();
        }
    }

    #[test]
    fn quitting_without_a_window_follows_the_lock() {
        let quit = |within, held: &[bool]| quit_titled(NOBODY, within, answers(held), || Ok(None)).unwrap();
        assert_eq!(quit(LONG, &[false]), Quit::NotRunning);
        assert_eq!(quit(LONG, &[true, true, false]), Quit::Done, "parti pendant l'attente");
        assert_eq!(quit(Duration::from_millis(50), &[true]), Quit::StillRunning, "jamais de fenêtre");
    }

    /// Le processus existe, sa première ligne n'est pas encore passée : ni verrou ni fenêtre.
    #[test]
    fn quitting_waits_for_a_program_still_loading_but_not_for_an_old_one() {
        let quit = |lead, held: &[bool]| quit_titled(NOBODY, LONG, answers(held), || Ok(Some(lead))).unwrap();
        assert_eq!(quit(Duration::ZERO, &[false, false, true, false]), Quit::Done, "chargé, puis fini");
        assert_eq!(quit(LOADING, &[false, true]), Quit::NotRunning, "trop ancien pour se charger encore");
        let almost = LOADING - Duration::from_millis(50);
        assert_eq!(quit(almost, &[false]), Quit::NotRunning, "il vieillit pendant l'attente");
    }
}
