//! Le clavier d'Azuria : Ctrl+Alt+Espace, et la touche Windows si l'utilisateur l'a demandée. Ce qui est écouté suit les
//! programmes présents ; les règles sont dans le cœur.

use azuria_core::keys::{Context, Reach, Rules, Verdict, WinKey};
use azuria_platform::keys::{Asked, Filter, Keyboard, State, Stop, watch};
use azuria_platform::process::Running;
use azuria_platform::windows;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Un jeu qui démarre en arrière-plan ne change pas l'application active : il faut regarder. 0,01 ms par coup d'œil.
const LOOK: Duration = Duration::from_secs(1);
/// Le crochet est redemandé de temps en temps, pour être remplacé (voir la plateforme).
const RENEW: Duration = Duration::from_secs(60);

/// Le fil de surveillance ; il tient celui du clavier.
pub struct Keys {
    thread: JoinHandle<Result<(), String>>,
    stop: Stop,
}

impl Keys {
    /// `asked` est appelé quand l'utilisateur demande le lanceur, sur le fil du clavier : il doit rendre la main aussitôt.
    pub fn start(rules: Rules, asked: impl Fn(Asked) + Send + 'static) -> Result<Keys, String> {
        let (ready, started) = channel();
        let work = move || {
            let keyboard = Keyboard::start(Box::new(Key(WinKey::default())), asked).map_err(|e| e.to_string())?;
            let period = rules.need_running().then_some(LOOK);
            let mut watched = Watched { rules, running: Running::default(), now: None };
            watch(period, |stop| _ = ready.send(stop), || watched.look(&keyboard)).map_err(|e| e.to_string())
        };
        let thread = std::thread::Builder::new().name("touches".into()).spawn(work).map_err(|e| e.to_string())?;
        match started.recv() {
            Ok(stop) => Ok(Keys { thread, stop }),
            Err(_) => Err(joined(thread).err().unwrap_or_else(|| "arrêtées avant d'avoir commencé".into())),
        }
    }

    /// Rend le clavier et attend que ce soit fait.
    pub fn finish(self) -> Result<(), String> {
        self.stop.stop();
        joined(self.thread)
    }
}

fn joined(thread: JoinHandle<Result<(), String>>) -> Result<(), String> {
    thread.join().unwrap_or_else(|_| Err("panique du fil des touches".into()))
}

/// La logique du cœur, telle que la plateforme l'attend.
struct Key(WinKey);

impl Filter for Key {
    fn resume(&mut self, pressed: &dyn Fn(u16) -> bool) {
        self.0 = WinKey::resume(pressed);
    }

    fn idle(&self) -> bool {
        self.0.idle()
    }

    fn on_key(&mut self, key: u16, down: bool, ours: bool) -> Option<u16> {
        match self.0.on_key(key, down, ours) {
            Verdict::Alone(key) => Some(key),
            Verdict::Pass => None,
        }
    }
}

/// Ce qui a été demandé au clavier, et ce qui est en place.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Placed {
    reach: Reach,
    state: Option<State>,
    at: Instant,
}

struct Watched {
    rules: Rules,
    running: Running,
    now: Option<Placed>,
}

impl Watched {
    fn look(&mut self, keyboard: &Keyboard) {
        let active = windows::active();
        let programs = self.running.refresh();
        let name = |id| programs?.iter().find(|(process, _)| *process == id).map(|(_, name)| name.as_str());
        let names: Option<Vec<String>> =
            self.rules.need_running().then(|| Some(programs?.iter().map(|(_, name)| name.clone()).collect())).flatten();
        let reach = self.rules.decide(&Context {
            active: active.and_then(|active| name(active.process)),
            fullscreen: active.is_some_and(|active| active.fullscreen),
            running: names.as_deref(),
        });
        let wanted = wanted(reach);
        // Déjà en place. Le crochet est quand même redemandé de temps en temps, et ce qui a manqué est retenté.
        if self.now.is_some_and(|now| {
            now.reach == reach && now.state == Some(wanted) && (!wanted.hook || now.at.elapsed() < RENEW)
        }) {
            return;
        }
        let state = keyboard.apply(wanted);
        let before = self.now.replace(Placed { reach, state, at: Instant::now() });
        self.tell(before, wanted, state);
    }

    /// Le crochet se dit toujours, pour le journal des essais avec les jeux ; le reste, seulement en cas de problème.
    fn tell(&self, before: Option<Placed>, wanted: State, state: Option<State>) {
        let hook = |state: Option<State>| state.is_some_and(|state| state.hook);
        let was = before.and_then(|before| before.state);
        if hook(state) != hook(was) {
            eprintln!("azuria: crochet clavier {}", if hook(state) { "posé" } else { "retiré" });
        }
        if state != Some(wanted) && before.is_none_or(|before| before.state != state) {
            let missing = match state {
                None => "le clavier ne répond pas",
                Some(state) if wanted.shortcut && !state.shortcut => "Ctrl+Alt+Espace est pris par un autre programme",
                Some(_) => "touche Windows impossible à suivre",
            };
            eprintln!("azuria: {missing} ; nouvel essai au prochain changement d'application");
        }
    }
}

fn wanted(reach: Reach) -> State {
    State { shortcut: reach != Reach::Off, hook: reach == Reach::Full }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hook_is_only_for_the_widest_reach() {
        let state = |shortcut, hook| State { shortcut, hook };
        assert_eq!(
            [Reach::Full, Reach::Shortcut, Reach::Off].map(wanted),
            [state(true, true), state(true, false), state(false, false)]
        );
    }

    #[test]
    fn the_key_of_the_core_is_heard_by_the_platform() {
        let mut key = Key(WinKey::default());
        assert_eq!(key.on_key(0x5B, true, false), None);
        assert!(!key.idle());
        assert_eq!(key.on_key(0x5B, false, false), Some(0x5B));
        key.resume(&|pressed| pressed == 0x41);
        assert!(!key.idle());
    }
}
