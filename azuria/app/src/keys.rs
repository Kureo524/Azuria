//! Le clavier d'Azuria : Ctrl+Alt+Espace, et la touche Windows si l'utilisateur l'a demandée. Ce qui est écouté suit les
//! programmes présents ; les règles sont dans le cœur.

use azuria_core::keys::{Context, Reach, Rules, Verdict, WinKey, resting};
use azuria_platform::keys::{Asked, Key, Keyboard, RENEW, State, Stop, pressed, watch};
use azuria_platform::process::Running;
use azuria_platform::windows;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Un jeu qui démarre en arrière-plan ne change pas l'application active : il faut regarder. 0,01 ms par coup d'œil.
const LOOK: Duration = Duration::from_secs(1);

/// Le fil de surveillance ; il tient celui du clavier.
pub struct Keys {
    thread: JoinHandle<Result<(), String>>,
    stop: Stop,
}

impl Keys {
    /// `asked` est appelé quand l'utilisateur demande le lanceur. Il a son propre fil : même lent, il ne retient pas la frappe.
    pub fn start(rules: Rules, asked: impl Fn(Asked) + Send + 'static) -> Result<Keys, String> {
        let (asks, asking) = channel();
        std::thread::Builder::new()
            .name("demandes".into())
            .spawn(move || asking.into_iter().for_each(asked))
            .map_err(|e| e.to_string())?;
        let (ready, started) = channel();
        let work = move || {
            let mut key = WinKey::default();
            let alone =
                move |event: Key| matches!(key.on_key(event.code, event.down, event.ours, pressed), Verdict::Alone(_));
            let keyboard = Keyboard::start(Box::new(alone), || resting(pressed), move |by| _ = asks.send(by))
                .map_err(|e| e.to_string())?;
            let period = rules.need_running().then_some(LOOK);
            let mut watched = Watched { rules, running: Running::default(), last: None, placed: State::default() };
            let done = watch(period, |stop| _ = ready.send(stop), || watched.look(&keyboard));
            drop(keyboard); // attend que tout soit rendu
            if watched.placed.hook {
                say!("azuria: crochet clavier retiré");
            }
            done.map_err(|e| e.to_string())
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

struct Watched {
    rules: Rules,
    running: Running,
    /// Dernier ordre : ce qui était voulu, la réponse, et quand.
    last: Option<(State, Option<State>, Instant)>,
    /// Ce qui est en place, d'après la dernière réponse.
    placed: State,
}

impl Watched {
    fn look(&mut self, keyboard: &Keyboard) {
        let active = windows::active();
        let running = self.running.refresh();
        let name = |id| running?.iter().find(|(process, _)| *process == id).map(|(_, name)| name.as_str());
        let wanted = wanted(self.rules.decide(&Context {
            active: active.and_then(|active| name(active.process)),
            fullscreen: active.is_some_and(|active| active.fullscreen),
            running,
        }));
        // Déjà en place. Redemandé quand même de temps en temps : le crochet est alors remplacé, et un raccourci perdu repris.
        let fresh = |at: Instant| at.elapsed() < RENEW;
        if self.last.is_some_and(|(before, answer, at)| before == wanted && answer == Some(wanted) && fresh(at)) {
            return;
        }
        let answer = keyboard.apply(wanted);
        let told = messages(self.last.map(|(wanted, answer, _)| (wanted, answer)), self.placed, wanted, answer);
        told.iter().for_each(|line| say!("azuria: {line}"));
        self.placed = answer.unwrap_or(self.placed);
        self.last = Some((wanted, answer, Instant::now()));
    }
}

fn wanted(reach: Reach) -> State {
    State { shortcut: reach != Reach::Off, hook: reach == Reach::Full }
}

/// Ce qu'il faut dire. Le crochet se dit toujours, et seulement une fois confirmé : ces lignes servent de preuve dans les essais avec
/// les jeux. Un problème se dit une fois, tant qu'il reste le même.
fn messages(
    last: Option<(State, Option<State>)>,
    placed: State,
    wanted: State,
    answer: Option<State>,
) -> Vec<&'static str> {
    let mut lines = Vec::new();
    if let Some(now) = answer
        && now.hook != placed.hook
    {
        lines.push(if now.hook { "crochet clavier posé" } else { "crochet clavier retiré" });
    }
    if last == Some((wanted, answer)) {
        return lines;
    }
    match answer {
        None => lines.push("le clavier ne répond pas : son état est inconnu, nouvel essai"),
        Some(now) => {
            if wanted.shortcut && !now.shortcut {
                lines.push("Ctrl+Alt+Espace est pris par un autre programme, nouvel essai plus tard");
            }
            if wanted.hook && !now.hook {
                lines.push("crochet clavier refusé par Windows, nouvel essai plus tard");
            }
            if !wanted.hook && now.hook {
                lines.push("crochet clavier TOUJOURS EN PLACE : Windows a refusé de le retirer, nouvel essai");
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn state(shortcut: bool, hook: bool) -> State {
        State { shortcut, hook }
    }
    const FULL: State = state(true, true);
    const SHORTCUT: State = state(true, false);

    #[test]
    fn the_hook_is_only_for_the_widest_reach() {
        assert_eq!([Reach::Full, Reach::Shortcut, Reach::Off].map(wanted), [FULL, SHORTCUT, state(false, false)]);
    }

    #[test]
    fn the_hook_is_told_only_once_confirmed() {
        let nothing = State::default();
        assert_eq!(messages(None, nothing, FULL, Some(FULL)), ["crochet clavier posé"]);
        assert!(messages(None, nothing, SHORTCUT, Some(SHORTCUT)).is_empty(), "rien à dire sans crochet");
        // Un jeu arrive, et le clavier tarde : rien n'est affirmé avant sa réponse.
        let silent = messages(Some((FULL, Some(FULL))), FULL, SHORTCUT, None);
        assert_eq!(silent, ["le clavier ne répond pas : son état est inconnu, nouvel essai"]);
        assert!(messages(Some((SHORTCUT, None)), FULL, SHORTCUT, None).is_empty(), "dit une fois");
        let done = messages(Some((SHORTCUT, None)), FULL, SHORTCUT, Some(SHORTCUT));
        assert_eq!(done, ["crochet clavier retiré"]);
        // Windows refuse de le retirer.
        let stuck = messages(Some((FULL, Some(FULL))), FULL, SHORTCUT, Some(FULL));
        assert!(stuck.len() == 1 && stuck[0].contains("TOUJOURS EN PLACE"), "{stuck:?}");
        assert_eq!(messages(Some((SHORTCUT, Some(FULL))), FULL, SHORTCUT, Some(SHORTCUT)), ["crochet clavier retiré"]);
    }

    #[test]
    fn a_shortcut_taken_by_another_is_told_once() {
        let none = State::default();
        let told = messages(None, none, SHORTCUT, Some(none));
        assert!(told.len() == 1 && told[0].starts_with("Ctrl+Alt+Espace est pris"), "{told:?}");
        assert!(messages(Some((SHORTCUT, Some(none))), none, SHORTCUT, Some(none)).is_empty());
        let told = messages(None, none, FULL, Some(SHORTCUT));
        assert!(told.len() == 1 && told[0].contains("refusé"), "{told:?}");
    }
}
