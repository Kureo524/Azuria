//! Le clavier : Ctrl+Alt+Espace, demandé à Windows, et en option le crochet qui voit la touche Windows seule.
//!
//! Le crochet (`WH_KEYBOARD_LL`) est appelé dans notre propre processus : rien n'est chargé ailleurs. Il ne lit que le code de
//! la touche, n'enregistre rien, et ne retient qu'un événement, le relâchement de la touche Windows seule. Un fil à part ne fait
//! que cela : une Azuria occupée ne ralentit pas la frappe.

use crate::instance::Result;
use crate::windows;
use ::windows::Win32::Foundation::{ERROR_INVALID_HOOK_HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY,
    VK_RMENU, VK_SPACE,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_HOTKEY, WM_KEYDOWN, WM_QUIT,
    WM_SYSKEYDOWN, WM_TIMER,
};
use ::windows::core::Error;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Signe les événements envoyés par Azuria.
const OURS: usize = 0x415A_5553;
/// Code que Windows n'attribue à aucune touche : sans effet, mais la touche Windows n'est plus « seule ».
const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
/// Un ordre attend dans la file.
const ORDER: u32 = WM_APP + 1;
/// Le crochet a vu la touche Windows seule.
const ALONE: u32 = WM_APP + 2;
/// Windows retire sans rien dire un crochet qu'il juge trop lent : redemandé après ce délai, il est remplacé.
pub const RENEW: Duration = Duration::from_secs(60);
/// Temps laissé au fil du clavier pour obéir.
const OBEY: Duration = Duration::from_millis(500);

/// Ce qui a demandé le lanceur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Shortcut,
    WindowsKey,
}

/// La logique du crochet, écrite dans le cœur. Vrai : ce relâchement est celui de la touche Windows seule, à retenir. Doit
/// être brève.
pub type Filter = Box<dyn FnMut(Key) -> bool + Send>;

/// Une touche vue par le crochet.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    pub code: u16,
    pub down: bool,
    /// Envoyée par Azuria.
    pub ours: bool,
}

/// Cette touche est-elle enfoncée ? Pendant un appel du crochet : juste avant l'événement en cours.
pub fn pressed(key: u16) -> bool {
    // SAFETY: lecture d'état. Le bit de poids fort dit si la touche est enfoncée.
    unsafe { GetAsyncKeyState(key.into()) < 0 }
}

/// Ce qui est en place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub shortcut: bool,
    pub hook: bool,
}

/// Le fil du clavier. Tout est rendu quand la valeur disparaît, et par Windows si Azuria meurt.
pub struct Keyboard {
    id: u32,
    orders: Sender<(State, Sender<State>)>,
    thread: Option<JoinHandle<()>>,
}

impl Keyboard {
    /// Rien n'est encore écouté. `asked` est appelé sur ce fil : il doit rendre la main aussitôt.
    /// `resting` : le crochet peut être remplacé maintenant.
    pub fn start(
        filter: Filter,
        resting: fn() -> bool,
        asked: impl Fn(Asked) + Send + 'static,
    ) -> std::io::Result<Keyboard> {
        let (orders, inbox) = channel();
        let (ready, started) = channel();
        let work = move || {
            let mut message = MSG::default();
            // SAFETY: fil courant. La lecture crée sa file de messages, sans quoi un ordre déposé serait perdu.
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                let _ = PeekMessageW(&mut message, None, WM_APP, WM_APP, PM_NOREMOVE);
                let _ = ready.send(GetCurrentThreadId());
            }
            serve(&inbox, filter, resting, &asked);
        };
        let thread = std::thread::Builder::new().name("clavier".into()).spawn(work)?;
        let id = started.recv().map_err(|_| std::io::Error::other("le fil du clavier s'est arrêté"))?;
        Ok(Keyboard { id, orders, thread: Some(thread) })
    }

    /// Met en place ce qui est demandé, et rend ce qui l'est **vraiment** : le raccourci peut être pris par un autre
    /// programme. `None` : pas de réponse à temps.
    pub fn apply(&self, wanted: State) -> Option<State> {
        let (reply, done) = channel();
        self.orders.send((wanted, reply)).ok()?;
        // SAFETY: un message déposé, sans pointeur ; si le fil est fini, l'appel échoue.
        unsafe { PostThreadMessageW(self.id, ORDER, WPARAM(0), LPARAM(0)) }.ok()?;
        done.recv_timeout(OBEY).ok()
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        // SAFETY: un message déposé, sans pointeur.
        let _ = unsafe { PostThreadMessageW(self.id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

thread_local!(static FILTER: RefCell<Option<Filter>> = const { RefCell::new(None) });

fn serve(inbox: &Receiver<(State, Sender<State>)>, filter: Filter, resting: fn() -> bool, asked: &impl Fn(Asked)) {
    FILTER.set(Some(filter));
    let mut held = Held { shortcut: false, hook: None };
    let mut message = MSG::default();
    // SAFETY: messages de ce fil, qui n'a pas de fenêtre. C'est aussi pendant cette lecture que Windows appelle le crochet.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            // AltGr vaut Ctrl+Alt pour Windows : « { » puis Espace, tapés vite, demanderaient le lanceur.
            WM_HOTKEY if pressed(VK_RMENU.0) => held.give_space_back(),
            WM_HOTKEY => asked(Asked::Shortcut),
            ALONE => asked(Asked::WindowsKey),
            ORDER => {
                for (wanted, reply) in inbox.try_iter() {
                    held.set_shortcut(wanted.shortcut);
                    held.set_hook(wanted.hook, resting);
                    let _ = reply.send(State { shortcut: held.shortcut, hook: held.hook.is_some() });
                }
            }
            _ => {}
        }
    }
}

/// Ce que ce fil tient ; rendu quand il finit.
struct Held {
    shortcut: bool,
    hook: Option<(HHOOK, Instant)>,
}

impl Held {
    fn set_shortcut(&mut self, wanted: bool) {
        if wanted == self.shortcut {
            return;
        }
        // SAFETY: raccourci déposé dans la file de ce fil, puis retiré par lui.
        self.shortcut = unsafe {
            if wanted {
                RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0.into()).is_ok()
            } else {
                UnregisterHotKey(None, 1).is_err()
            }
        };
    }

    /// Windows a déjà retiré cet Espace à l'application, or AltGr+Espace y écrit parfois quelque chose (le « _ » du bépo). Il est
    /// retapé, raccourci lâché le temps de l'envoi. Pas en plein écran : un jeu n'écrit rien, et n'a pas à recevoir une touche
    /// simulée. Refusé par Windows si l'application est en administrateur.
    fn give_space_back(&mut self) {
        // Rendu entre-temps : cette demande attendait dans la file, et le reprendre l'enlèverait à une partie.
        if !self.shortcut || windows::active().is_some_and(|active| active.fullscreen) {
            return;
        }
        self.set_shortcut(false);
        let space = |flags| input(VK_SPACE, 0x39, flags);
        send(&[space(KEYBD_EVENT_FLAGS(0)), space(KEYEVENTF_KEYUP)]);
        self.set_shortcut(true);
    }

    fn set_hook(&mut self, wanted: bool, resting: fn() -> bool) {
        if let Some((hook, since)) = self.hook
            && (!wanted || since.elapsed() >= RENEW && resting())
        {
            // SAFETY: crochet posé par ce fil.
            match unsafe { UnhookWindowsHookEx(hook) } {
                // Déjà retiré par Windows : il n'existe plus. Toute autre erreur : on ne prétend pas l'avoir retiré.
                Err(error) if error.code() != ERROR_INVALID_HOOK_HANDLE.to_hresult() => {}
                _ => self.hook = None,
            }
        }
        if wanted && self.hook.is_none() {
            // SAFETY: rappel statique, appelé sur ce fil pendant qu'il lit ses messages.
            let posted = unsafe {
                let module = GetModuleHandleW(None).map(Into::into).ok();
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0)
            };
            self.hook = posted.ok().map(|hook| (hook, Instant::now()));
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.set_hook(false, || true);
        self.set_shortcut(false);
    }
}

unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: pour ce code, Windows passe une structure valable pendant l'appel.
        let event = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let key = Key { code: event.vkCode as u16, down, ours: event.dwExtraInfo == OURS };
        let judge = |filter: &mut Option<Filter>| filter.as_mut().is_some_and(|filter| filter(key));
        // Un appel pendant un autre (envoi ci-dessous) : l'événement est à nous, il passe.
        if FILTER.with(|filter| filter.try_borrow_mut().is_ok_and(|mut filter| judge(&mut filter))) && release(event) {
            // SAFETY: un message déposé à ce fil : le lanceur n'est pas demandé pendant la frappe.
            let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), ALONE, WPARAM(0), LPARAM(0)) };
            return LRESULT(1);
        }
    }
    // SAFETY: arguments reçus de Windows, rendus tels quels.
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Relâche la touche Windows après une touche sans effet. Faux si Windows a refusé : le vrai relâchement doit alors passer, pour
/// qu'elle ne reste jamais enfoncée.
fn release(key: &KBDLLHOOKSTRUCT) -> bool {
    let up = KEYEVENTF_KEYUP;
    // Le code matériel de la vraie touche : un bureau à distance ou une machine virtuelle ne lit que lui.
    let real = input(VIRTUAL_KEY(key.vkCode as u16), key.scanCode as u16, up | KEYEVENTF_EXTENDEDKEY);
    let events = [input(NOTHING, 0, KEYBD_EVENT_FLAGS(0)), input(NOTHING, 0, up), real];
    let sent = send(&events);
    if sent == 1 {
        send(&events[1..2]); // la touche sans effet ne reste pas enfoncée
    }
    sent == 3
}

/// Un événement signé d'Azuria.
fn input(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let ki = KEYBDINPUT { wVk: key, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OURS };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

fn send(events: &[INPUT]) -> u32 {
    // SAFETY: tableau à nous, de la taille annoncée.
    unsafe { SendInput(events, size_of::<INPUT>() as i32) }
}

/// De quoi arrêter [`watch`] depuis un autre fil.
#[derive(Clone, Copy, Debug)]
pub struct Stop(u32);

impl Stop {
    pub fn stop(self) {
        // SAFETY: un message déposé, sans pointeur ; si le fil est fini, l'appel échoue sans effet.
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

/// L'annonce d'une nouvelle application active arrive parfois avant que Windows ne la donne : second coup d'œil ensuite.
const AGAIN: u32 = 100;

/// Appelle `on` une fois, puis à chaque changement d'application active, et tous les `period` s'il y en a une. Ce fil est à elle
/// seule. `ready` reçoit de quoi arrêter, avant le premier appel.
pub fn watch(period: Option<Duration>, ready: impl FnOnce(Stop), mut on: impl FnMut()) -> Result<()> {
    struct Hook(HWINEVENTHOOK);
    impl Drop for Hook {
        fn drop(&mut self) {
            // SAFETY: abonnement pris sur ce fil.
            let _ = unsafe { UnhookWinEvent(self.0) };
        }
    }
    let mut message = MSG::default();
    // SAFETY: fil courant ; rappel hors contexte, appelé sur ce fil pendant qu'il lit ses messages.
    let (hook, timer) = unsafe {
        let _ = PeekMessageW(&mut message, None, WM_APP, WM_APP, PM_NOREMOVE);
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(active), 0, 0, flags);
        let timer = period.map(|period| SetTimer(None, 0, period.as_millis() as u32, None));
        (Hook(hook), timer)
    };
    // Sans l'un des deux, l'arrivée d'un jeu passerait inaperçue.
    if hook.0.is_invalid() || timer == Some(0) {
        return Err(Error::from_thread());
    }
    // SAFETY: lecture sans précondition.
    ready(Stop(unsafe { GetCurrentThreadId() }));
    on();
    let mut again = 0;
    // SAFETY: messages de ce fil, qui n'a pas de fenêtre.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            ORDER => {
                on();
                // SAFETY: minuterie de ce fil ; la même, encore armée, repart de zéro.
                again = unsafe { SetTimer(None, again, AGAIN, None) };
            }
            WM_TIMER => {
                if message.wParam.0 == again {
                    // SAFETY: minuterie de ce fil : un seul coup.
                    let _ = unsafe { KillTimer(None, again) };
                    again = 0;
                }
                on();
            }
            // SAFETY: message reçu ci-dessus.
            _ => _ = unsafe { DispatchMessageW(&message) },
        }
    }
    if let Some(timer) = timer {
        // SAFETY: minuterie de ce fil.
        let _ = unsafe { KillTimer(None, timer) };
    }
    Ok(())
}

unsafe extern "system" fn active(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    // SAFETY: un message déposé à ce fil, celui de `watch`.
    let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), ORDER, WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aucun test ne pose le crochet : `keys_check.py --hook` le fait, sur une machine jetable.
    fn keyboard() -> Keyboard {
        Keyboard::start(Box::new(|_| false), || true, |_| ()).unwrap()
    }

    #[test]
    fn the_shortcut_is_taken_once_and_given_back() {
        let on = State { shortcut: true, hook: false };
        let first = keyboard();
        assert_eq!(first.apply(State::default()), Some(State::default()));
        if first.apply(on) != Some(on) {
            return; // déjà pris sur ce PC, par une vraie Azuria par exemple
        }
        assert_eq!(first.apply(on), Some(on), "le redemander ne change rien");
        let second = keyboard();
        assert_eq!(second.apply(on), Some(State::default()), "pris : dit, pas caché");
        assert_eq!(first.apply(State::default()), Some(State::default()));
        assert_eq!(second.apply(on), Some(on));
        drop(second);
        assert_eq!(first.apply(on), Some(on), "rendu à la fin");
    }

    #[test]
    fn a_new_active_application_is_looked_at_twice_and_then_nothing_runs() {
        let (stops, stop) = channel();
        let (calls, called) = channel();
        let thread = std::thread::spawn(move || {
            watch(None, |stop| stops.send(stop).unwrap(), || calls.send(Instant::now()).unwrap())
        });
        let stop = stop.recv().unwrap();
        let next = || called.recv_timeout(Duration::from_millis(400));
        next().unwrap();
        // L'application active de ce PC peut changer pendant l'essai : il est alors refait.
        let exact = (0..10).any(|_| {
            while next().is_ok() {}
            // SAFETY: un message déposé, sans pointeur, au fil ci-dessus.
            unsafe { PostThreadMessageW(stop.0, ORDER, WPARAM(0), LPARAM(0)) }.unwrap();
            let (Ok(first), Ok(second), Err(_)) = (next(), next(), next()) else { return false };
            second - first >= Duration::from_millis(80)
        });
        stop.stop();
        thread.join().unwrap().unwrap();
        assert!(exact);
    }

    #[test]
    fn the_watch_calls_once_then_by_period_and_stops() {
        let (stops, stop) = channel();
        let (calls, called) = channel();
        let thread = std::thread::spawn(move || {
            watch(Some(Duration::from_millis(50)), |stop| stops.send(stop).unwrap(), || calls.send(()).unwrap())
        });
        let stop = stop.recv().unwrap();
        for _ in 0..3 {
            called.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        stop.stop();
        thread.join().unwrap().unwrap();
    }
}
