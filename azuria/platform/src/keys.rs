//! Le clavier : Ctrl+Alt+Espace, demandé à Windows, et en option le crochet qui voit la touche Windows seule.
//!
//! Le crochet (`WH_KEYBOARD_LL`) est appelé dans notre propre processus : rien n'est chargé ailleurs. Il ne lit que le code de
//! la touche, n'enregistre rien, et ne retient qu'un événement, le relâchement de la touche Windows seule. Un fil à part ne fait
//! que cela : une Azuria occupée ne ralentit pas la frappe.

use crate::instance::Result;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_INVALID_HOOK_HANDLE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MOD_ALT,
    MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_RMENU, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_HOTKEY, WM_KEYDOWN, WM_QUIT,
    WM_SYSKEYDOWN, WM_TIMER,
};
use windows::core::Error;

/// Signe les événements envoyés par Azuria.
const OURS: usize = 0x415A_5553;
/// Code que Windows n'attribue à aucune touche : sans effet, mais la touche Windows n'est plus « seule ».
const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
/// Un ordre attend dans la file.
const ORDER: u32 = WM_APP + 1;
/// Le crochet a vu la touche Windows seule.
const ALONE: u32 = WM_APP + 2;
/// Windows retire sans rien dire un crochet qu'il juge trop lent : on le remplace de temps en temps.
const RENEW: Duration = Duration::from_secs(60);
/// Temps laissé au fil du clavier pour obéir.
const OBEY: Duration = Duration::from_millis(500);

/// Ce qui a demandé le lanceur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Shortcut,
    WindowsKey,
}

/// La logique du crochet, écrite dans le cœur.
pub trait Filter: Send {
    /// Le crochet vient d'être posé : `pressed` dit quelles touches sont enfoncées.
    fn resume(&mut self, pressed: &dyn Fn(u16) -> bool);
    /// Aucune touche n'est enfoncée.
    fn idle(&self) -> bool;
    /// `Some` : ce relâchement est celui de la touche Windows seule, à retenir. Doit être bref.
    fn on_key(&mut self, key: u16, down: bool, ours: bool) -> Option<u16>;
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
    pub fn start(filter: Box<dyn Filter>, asked: impl Fn(Asked) + Send + 'static) -> std::io::Result<Keyboard> {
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
            serve(&inbox, filter, &asked);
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

thread_local!(static FILTER: RefCell<Option<Box<dyn Filter>>> = const { RefCell::new(None) });

fn serve(inbox: &Receiver<(State, Sender<State>)>, filter: Box<dyn Filter>, asked: &impl Fn(Asked)) {
    FILTER.set(Some(filter));
    let mut held = Held { shortcut: false, hook: None };
    let mut message = MSG::default();
    // SAFETY: messages de ce fil, qui n'a pas de fenêtre. C'est aussi pendant cette lecture que Windows appelle le crochet.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            // AltGr vaut Ctrl+Alt pour Windows : « { » puis Espace, tapés vite, demanderaient le lanceur.
            WM_HOTKEY if !pressed(VK_RMENU.0) => asked(Asked::Shortcut),
            ALONE => asked(Asked::WindowsKey),
            ORDER => {
                for (wanted, reply) in inbox.try_iter() {
                    held.set_shortcut(wanted.shortcut);
                    held.set_hook(wanted.hook);
                    let _ = reply.send(State { shortcut: held.shortcut, hook: held.hook.is_some() });
                }
            }
            _ => {}
        }
    }
}

fn pressed(key: u16) -> bool {
    // SAFETY: lecture d'état. Le bit de poids fort dit si la touche est enfoncée.
    unsafe { GetAsyncKeyState(key.into()) < 0 }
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

    fn set_hook(&mut self, wanted: bool) {
        let idle = || FILTER.with_borrow(|filter| filter.as_ref().is_none_or(|filter| filter.idle()));
        if let Some((hook, since)) = self.hook
            && (!wanted || since.elapsed() > RENEW && idle())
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
            // Après la pose : une touche relâchée entre-temps sera encore livrée au crochet ; l'inverse la perdrait.
            FILTER.with_borrow_mut(|filter| filter.iter_mut().for_each(|filter| filter.resume(&pressed)));
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.set_hook(false);
        self.set_shortcut(false);
    }
}

unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: pour ce code, Windows passe une structure valable pendant l'appel.
        let event = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let judge = |filter: &mut Option<Box<dyn Filter>>| {
            filter.as_mut()?.on_key(event.vkCode as u16, down, event.dwExtraInfo == OURS)
        };
        // Un appel pendant un autre (envoi ci-dessous) : l'événement est à nous, il passe.
        let alone = FILTER.with(|filter| filter.try_borrow_mut().ok().and_then(|mut filter| judge(&mut filter)));
        if let Some(key) = alone
            && release(key)
        {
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
fn release(key: u16) -> bool {
    let event = |key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } },
    };
    let down = KEYBD_EVENT_FLAGS(0);
    let events = [event(NOTHING, down), event(NOTHING, KEYEVENTF_KEYUP), event(VIRTUAL_KEY(key), KEYEVENTF_KEYUP)];
    // SAFETY: tableau à nous, de la taille annoncée.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
    if sent == 1 {
        // SAFETY: de même : la touche sans effet ne reste pas enfoncée.
        unsafe { SendInput(&events[1..2], size_of::<INPUT>() as i32) };
    }
    sent == 3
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
    // SAFETY: messages de ce fil, qui n'a pas de fenêtre.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            ORDER | WM_TIMER => on(),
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

unsafe extern "system" fn active(
    _: HWINEVENTHOOK,
    _: u32,
    _: windows::Win32::Foundation::HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // SAFETY: un message déposé à ce fil, celui de `watch`.
    let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), ORDER, WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aucun test ne pose le crochet : `keys_check.py --hook` le fait, sur une machine jetable.
    struct Nothing;

    impl Filter for Nothing {
        fn resume(&mut self, _: &dyn Fn(u16) -> bool) {}
        fn idle(&self) -> bool {
            true
        }
        fn on_key(&mut self, _: u16, _: bool, _: bool) -> Option<u16> {
            None
        }
    }

    #[test]
    fn the_shortcut_is_taken_once_and_given_back() {
        let on = State { shortcut: true, hook: false };
        let first = Keyboard::start(Box::new(Nothing), |_| ()).unwrap();
        assert_eq!(first.apply(State::default()), Some(State::default()));
        if first.apply(on) != Some(on) {
            return; // déjà pris sur ce PC, par une vraie Azuria par exemple
        }
        assert_eq!(first.apply(on), Some(on), "le redemander ne change rien");
        let second = Keyboard::start(Box::new(Nothing), |_| ()).unwrap();
        assert_eq!(second.apply(on), Some(State::default()), "pris : dit, pas caché");
        assert_eq!(first.apply(State::default()), Some(State::default()));
        assert_eq!(second.apply(on), Some(on));
        drop(second);
        assert_eq!(first.apply(on), Some(on), "rendu à la fin");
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
