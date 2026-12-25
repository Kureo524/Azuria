//! Ce qui arrive à la session : barres remontrées, Explorateur relancé, écrans changés, gardien mort, Windows qui se ferme.
//!
//! Le fil dort entre deux événements. Seules les fenêtres de l'Explorateur sont suivies, et seulement quand il en montre une.

use crate::guard::raw;
use crate::instance::Result;
use crate::taskbar::Bars;
use std::cell::{Cell, RefCell};
use std::os::windows::io::OwnedHandle;
use std::time::Duration;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WAIT_ABANDONED, WAIT_FAILED, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    CreateMutexW, INFINITE, ReleaseMutex, SetProcessShutdownParameters, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EVENT_OBJECT_SHOW, KillTimer, MSG, MSGFLT_ALLOW, MsgWaitForMultipleObjects, OBJID_WINDOW, PM_REMOVE, PeekMessageW,
    PostMessageW, QS_ALLINPUT, RegisterClassExW, RegisterWindowMessageW, SetTimer, WINDOW_EX_STYLE,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_CLOSE, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_SETTINGCHANGE,
    WM_TIMER, WNDCLASSEXW, WS_POPUP,
};
use windows::core::{Error, HSTRING, w};

/// Pourquoi le fil se réveille.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Les barres ou les écrans ont pu changer, ou le délai demandé est passé : à relire.
    Bars,
    /// Le programme surveillé de ce rang est fini.
    Gone(usize),
    /// Azuria s'arrête, ou Windows ferme la session.
    Stop,
}

/// Minuteries à un coup. `SOON` : l'Explorateur remontre ses barres une par une : lui répondre au milieu le relance. `SETTLED` : un changement d'écran arrive en
/// plusieurs fois, et ses calculs viennent après.
const SOON: (usize, u32) = (1, 100);
const SETTLED: (usize, u32) = (2, 500);
/// Demandée par l'appelant, voir [`Listener::wake`].
const WAKE: usize = 3;

thread_local! {
    static CHANGED: Cell<bool> = const { Cell::new(false) };
    static STOPPED: Cell<bool> = const { Cell::new(false) };
    /// La fenêtre de ce fil, et `SOON` déjà armée : une rafale ne la repousse pas.
    static WINDOW: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static DUE: Cell<bool> = const { Cell::new(false) };
    /// Que faire avant de répondre à Windows qui ferme la session, et si le fil attend (sinon, il est au milieu d'un geste).
    static ENDING: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    static WAITING: Cell<bool> = const { Cell::new(false) };
    static WATCHED: Cell<Option<Bars>> = const { Cell::new(None) };
    /// Le message que l'Explorateur diffuse quand il a recréé ses barres.
    static CREATED: Cell<u32> = const { Cell::new(0) };
}

/// À créer et à utiliser sur un seul fil.
pub struct Listener {
    window: HWND,
    bars: Bars,
    explorer: Option<(u32, HWINEVENTHOOK)>,
}

impl Listener {
    /// `ending` est appelé si Windows ferme la session, avant de lui répondre : ensuite, il peut arrêter ce programme à tout
    /// moment.
    pub fn new(bars: Bars, ending: impl Fn() + 'static) -> Result<Listener> {
        ENDING.set(Some(Box::new(ending)));
        CHANGED.set(false);
        STOPPED.set(false);
        WATCHED.set(Some(bars));
        // SAFETY: nom statique ; classe à nous, aucune donnée passée à la fenêtre. Fenêtre ordinaire jamais montrée : une
        // fenêtre « à messages seuls » ne reçoit pas ce que l'Explorateur diffuse.
        let window = unsafe {
            CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: GetModuleHandleW(None)?.into(),
                lpszClassName: w!("Azuria.Session"),
                ..Default::default()
            };
            RegisterClassExW(&class); // déjà enregistrée au second appel : la création le dira si c'est autre chose
            let none = WINDOW_EX_STYLE(0);
            CreateWindowExW(none, class.lpszClassName, w!("Azuria"), WS_POPUP, 0, 0, 0, 0, None, None, None, None)?
        };
        // Azuria lancé en administrateur : sans cela, Windows bloquerait l'annonce de l'Explorateur.
        // SAFETY: fenêtre à nous.
        let _ = unsafe { ChangeWindowMessageFilterEx(window, CREATED.get(), MSGFLT_ALLOW, None) };
        WINDOW.set(window);
        DUE.set(false);
        let mut listener = Listener { window, bars, explorer: None };
        listener.follow();
        Ok(listener)
    }

    pub fn stop(&self) -> Stop {
        Stop(self.window.0 as isize)
    }

    /// Donnera [`Event::Bars`] dans ce délai, une fois.
    pub fn wake(&self, delay: Duration) {
        arm((WAKE, delay.as_millis() as u32));
    }

    /// Dort jusqu'au prochain événement. Un même changement peut en donner plusieurs.
    pub fn next(&mut self, watched: &[OwnedHandle]) -> Result<Event> {
        WAITING.set(true);
        let event = self.wait(watched);
        WAITING.set(false);
        event
    }

    fn wait(&mut self, watched: &[OwnedHandle]) -> Result<Event> {
        let handles: Vec<HANDLE> = watched.iter().map(raw).collect();
        loop {
            let mut message = MSG::default();
            // SAFETY: messages de ce fil, le seul à utiliser cette valeur.
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: message reçu ci-dessus.
                unsafe { DispatchMessageW(&message) };
            }
            if STOPPED.get() {
                return Ok(Event::Stop);
            }
            if CHANGED.replace(false) {
                self.follow();
                return Ok(Event::Bars);
            }
            // SAFETY: poignées à nous, vivantes pendant l'attente. Les messages arrivés depuis la lecture la terminent.
            let woken = unsafe { MsgWaitForMultipleObjects(Some(&handles), false, INFINITE, QS_ALLINPUT) };
            if woken == WAIT_FAILED {
                return Err(Error::from_thread());
            }
            let index = (woken.0 - WAIT_OBJECT_0.0) as usize;
            if index < handles.len() {
                return Ok(Event::Gone(index));
            }
        }
    }

    /// Suit l'Explorateur du moment : relancé, c'est un autre processus.
    fn follow(&mut self) {
        let now = self.bars.process();
        if now == self.explorer.map(|(process, _)| process) {
            return;
        }
        self.unfollow();
        // Abonnement refusé : nouvel essai au prochain événement.
        self.explorer = now.and_then(|process| {
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            // SAFETY: rappel hors contexte, appelé sur ce fil par `next`, donc jamais après `drop`.
            let hook =
                unsafe { SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(shown), process, 0, flags) };
            (!hook.is_invalid()).then_some((process, hook))
        });
    }

    fn unfollow(&mut self) {
        if let Some((_, hook)) = self.explorer.take() {
            // SAFETY: abonnement pris sur ce fil.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.unfollow();
        // SAFETY: fenêtre de ce fil, détruite une seule fois : sa procédure refuse `WM_CLOSE`.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// De quoi arrêter l'écoute depuis un autre fil.
#[derive(Clone, Copy, Debug)]
pub struct Stop(isize);

impl Stop {
    pub fn stop(self) {
        // SAFETY: un message déposé ; si la fenêtre n'existe plus, l'appel échoue sans effet.
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn shown(_: HWINEVENTHOOK, _: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
    let whole = object == OBJID_WINDOW.0 && child == CHILDID_SELF as i32;
    if whole && WATCHED.get().is_some_and(|bars| bars.contains(window)) {
        soon();
    }
}

fn soon() {
    if !DUE.replace(true) {
        arm(SOON);
    }
}

fn arm((timer, delay): (usize, u32)) {
    // SAFETY: fenêtre de ce fil ; la même minuterie réarmée repart de zéro.
    unsafe { SetTimer(Some(WINDOW.get()), timer, delay, None) };
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_CLOSE => STOPPED.set(true),
        WM_ENDSESSION if w.0 != 0 => {
            STOPPED.set(true);
            // Au milieu d'un geste, le fil le finit, voit l'arrêt et rend le bureau aussitôt.
            if WAITING.replace(false) {
                ENDING.with_borrow(|ending| ending.iter().for_each(|ending| ending()));
            }
        }
        WM_TIMER => {
            // SAFETY: minuterie de notre fenêtre : un seul coup.
            let _ = unsafe { KillTimer(Some(window), w.0) };
            if w.0 == SOON.0 {
                DUE.set(false);
            }
            CHANGED.set(true);
        }
        _ if message == WM_DISPLAYCHANGE
            || message == WM_SETTINGCHANGE
            || (message != 0 && message == CREATED.get()) =>
        {
            soon();
            arm(SETTLED);
        }
        // SAFETY: traitement par défaut des arguments reçus de Windows.
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

/// Demande à Windows de prévenir ce programme avant les autres quand il ferme la session : le bureau est rendu avant que
/// l'Explorateur n'enregistre ses réglages.
pub fn end_first() -> Result<()> {
    // SAFETY: deux nombres. 0x3FF : le premier rang permis aux applications ; elles sont à 0x280 d'habitude.
    unsafe { SetProcessShutdownParameters(0x3FF, 0) }
}

/// Fait `work` pendant qu'aucun autre Azuria ni gardien de la session ne le fait. `None` : occupé trop longtemps, rien n'est
/// fait. Un programme mort en plein travail ne bloque pas les autres.
pub fn alone<T>(name: &str, within: Duration, work: impl FnOnce() -> T) -> Result<Option<T>> {
    struct Held(HANDLE, bool);
    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: poignée à nous, fermée une seule fois ; verrou rendu par le fil qui l'a pris, seulement s'il l'a.
            unsafe {
                if self.1 {
                    let _ = ReleaseMutex(self.0);
                }
                let _ = CloseHandle(self.0);
            }
        }
    }
    // SAFETY: nom vivant pendant l'appel, pas d'attributs de sécurité.
    let mutex = unsafe { CreateMutexW(None, false, &HSTRING::from(format!("Local\\{name}"))) }?;
    let mut held = Held(mutex, false);
    // SAFETY: poignée à nous.
    held.1 = matches!(unsafe { WaitForSingleObject(mutex, within.as_millis() as u32) }, WAIT_OBJECT_0 | WAIT_ABANDONED);
    Ok(held.1.then(work))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Other;
    use windows::Win32::UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW, SendMessageW};

    fn send(listener: &Listener, message: u32, w: usize) {
        // SAFETY: fenêtre de ce fil ; aucun de ces messages ne porte de pointeur.
        unsafe { SendMessageW(listener.window, message, Some(WPARAM(w)), Some(LPARAM(0))) };
    }

    /// Ni les vraies barres, ni celles des autres tests.
    const NO_BARS: Bars = Bars::test(&["Azuria.Test.NoBar"]);

    fn listener() -> Listener {
        Listener::new(NO_BARS, || ()).unwrap()
    }

    #[test]
    fn screens_settings_and_a_new_explorer_ask_for_a_look_then_another_once_settled() {
        let mut listener = listener();
        for message in [WM_DISPLAYCHANGE, WM_SETTINGCHANGE, CREATED.get()] {
            send(&listener, message, 0);
            let begun = std::time::Instant::now();
            assert_eq!(listener.next(&[]).unwrap(), Event::Bars);
            assert!(begun.elapsed() < Duration::from_millis(300), "bientôt");
            // Puis une fois calmé. Ce PC peut annoncer autre chose entre les deux.
            while begun.elapsed() < Duration::from_millis(400) {
                assert_eq!(listener.next(&[]).unwrap(), Event::Bars);
            }
            assert!(begun.elapsed() < Duration::from_millis(1500));
        }
    }

    #[test]
    fn a_bar_shown_by_the_explorer_is_told_even_after_its_restart() {
        const SHOWN: Bars = Bars::test(&["Azuria.Test.Shown"]);
        let mut listener = Listener::new(SHOWN, || ()).unwrap();
        for _ in 0..2 {
            let mut explorer = Other::launch(&std::env::current_exe().unwrap());
            explorer.ask("bar");
            send(&listener, CREATED.get(), 0); // il annonce ses barres
            let begun = std::time::Instant::now();
            while begun.elapsed() < Duration::from_millis(450) {
                assert_eq!(listener.next(&[]).unwrap(), Event::Bars);
            }
            explorer.ask("show");
            assert_eq!(listener.next(&[]).unwrap(), Event::Bars, "sans cela, ce test attendrait sans fin");
        }
    }

    #[test]
    fn it_wakes_when_asked() {
        let mut listener = listener();
        let begun = std::time::Instant::now();
        listener.wake(Duration::from_millis(250));
        while begun.elapsed() < Duration::from_millis(200) {
            assert_eq!(listener.next(&[]).unwrap(), Event::Bars); // ou plus tôt, si ce PC change pendant le test
        }
    }

    #[test]
    fn it_stops_on_our_order() {
        let mut listener = listener();
        let stop = listener.stop();
        std::thread::spawn(move || stop.stop()).join().unwrap();
        while listener.next(&[]).unwrap() != Event::Stop {}
    }

    #[test]
    fn the_desktop_is_given_back_before_windows_gets_its_answer() {
        let done = std::rc::Rc::new(Cell::new(0));
        let count = done.clone();
        let mut listener = Listener::new(NO_BARS, move || count.set(count.get() + 1)).unwrap();
        // Un autre fil envoie et attend la réponse, comme Windows ; elle n'arrive que pendant `next`.
        let window = listener.window.0 as isize;
        let end = move |w| {
            // SAFETY: message sans pointeur, à une fenêtre qui vit jusqu'à la fin du test.
            unsafe { SendMessageW(HWND(window as *mut _), WM_ENDSESSION, Some(WPARAM(w)), Some(LPARAM(0))) };
        };
        std::thread::spawn(move || {
            end(0); // fermeture annulée
            end(1);
        });
        while listener.next(&[]).unwrap() != Event::Stop {}
        assert_eq!(done.get(), 1);
        send(&listener, WM_ENDSESSION, 1);
        assert_eq!(done.get(), 1, "au milieu d'un geste, le fil finit d'abord");
    }

    #[test]
    fn the_end_of_a_watched_program_is_told_with_its_rank() {
        let mut listener = listener();
        let program = std::env::current_exe().unwrap();
        let start =
            |list: &str| std::process::Command::new(&program).arg(list).stdout(std::process::Stdio::null()).spawn();
        let mut first = std::process::Command::new(&program)
            .args(["--exact", "session::tests::sleeps", "--ignored"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // SAFETY: copie d'une poignée vivante.
        let alive = std::os::windows::io::AsHandle::as_handle(&first).try_clone_to_owned().unwrap();
        let short = OwnedHandle::from(start("--list").unwrap());
        let gone = loop {
            match listener.next(&[alive.try_clone().unwrap(), short.try_clone().unwrap()]).unwrap() {
                Event::Bars => {} // un vrai changement sur ce PC pendant le test
                event => break event,
            }
        };
        assert_eq!(gone, Event::Gone(1));
        first.kill().unwrap();
        first.wait().unwrap();
    }

    /// Lancé par le test ci-dessus, dans un autre processus.
    #[test]
    #[ignore = "attend qu'on l'arrête"]
    fn sleeps() {
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn only_one_at_a_time_and_a_panic_gives_the_turn_back() {
        let name = format!("Azuria.Test.Alone.{}", std::process::id());
        let within = Duration::from_millis(50);
        let nested = alone(&name, within, || {
            let name = name.clone();
            std::thread::spawn(move || alone(&name, within, || ()).unwrap()).join().unwrap()
        });
        assert_eq!(nested.unwrap(), Some(None), "occupé : rien n'est fait");
        let panicked = std::panic::catch_unwind(|| alone(&name, within, || panic!("essai")).map(|_: Option<()>| ()));
        assert!(panicked.is_err());
        let after = std::thread::spawn(move || alone(&name, within, || 7).unwrap()).join().unwrap();
        assert_eq!(after, Some(7));
    }

    #[test]
    fn a_closed_listener_leaves_no_window() {
        let listener = listener();
        let window = listener.window;
        drop(listener);
        // SAFETY: une fenêtre détruite fait échouer l'appel, sans autre effet.
        let answer = unsafe { SendMessageTimeoutW(window, 0, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 100, None) };
        assert_eq!(answer.0, 0);
    }
}
