//! Le bureau de Windows, changé puis rendu. Azuria et ses gardiens passent tous par ici.
//!
//! L'état d'avant est écrit avant tout changement, et effacé seulement une fois le bureau vérifié. Il porte le nom de son
//! Azuria : le gardien d'une Azuria morte ne défait pas la session de la suivante.

use azuria_core::session::{Action, Bar, Saved, Taskbars, give_back, hide};
use azuria_platform::taskbar::{self, Bars};
use azuria_platform::{folders, session};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Le programme de secours, livré à côté d'`azuria.exe`.
pub const PROGRAM: &str = "azuria-recovery.exe";

/// Un seul programme à la fois change ou rend le bureau.
const LOCK: &str = "Azuria.Shell.Desktop";
const PATIENCE: Duration = Duration::from_secs(3);
/// Temps laissé aux barres pour glisser hors de l'écran avant d'être cachées : l'Explorateur les anime 400 ms, et remontre
/// celles qu'on cache en route (relevé le 25 décembre 2026).
const SLIDE: Duration = Duration::from_millis(500);
/// Après la barre principale, l'Explorateur remontre les autres avec ce retard (120 ms, relevé le 25 décembre 2026).
const ECHO: Duration = Duration::from_millis(300);
/// Temps laissé à Windows pour obéir.
const OBEY: Duration = Duration::from_secs(2);

/// Résultat de [`Desk::restore`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    Done,
    /// Déjà rendu, ou l'état d'une autre Azuria.
    NotOurs,
    /// L'Explorateur est absent ou n'a pas obéi, ou un autre programme s'en occupe : l'état est gardé, à réessayer.
    NotYet,
}

/// Ce que Windows montre et ce qu'on lui demande. Les tests en simulent un.
pub trait Desktop {
    fn read(&self) -> Taskbars;
    fn apply(&self, action: &Action);
    /// Temps à attendre avant de demander le masquage automatique (voir [`Bars::unsettled`]).
    fn unsettled(&self) -> Duration;
}

/// Le vrai bureau.
pub struct Real(pub Bars);

impl Desktop for Real {
    fn read(&self) -> Taskbars {
        let bars = self.0.list().into_iter().map(|(screen, visible)| Bar { screen, visible }).collect();
        Taskbars { auto_hide: taskbar::auto_hide(), bars }
    }

    fn apply(&self, action: &Action) {
        match action {
            Action::Show(screen) => self.0.show(screen, true),
            Action::Hide(screen) => self.0.show(screen, false),
            Action::AutoHide(on) => {
                taskbar::set_auto_hide(*on);
                if *on {
                    std::thread::sleep(SLIDE);
                }
            }
        }
    }

    fn unsettled(&self) -> Duration {
        self.0.unsettled()
    }
}

/// L'état gardé, s'il y en a un.
enum Kept {
    Nothing,
    /// Fichier abîmé ou refusé par Windows.
    Unreadable,
    Saved(Saved),
}

/// Le bureau, et le fichier de son état d'avant.
pub struct Desk<D> {
    desktop: D,
    file: PathBuf,
    lock: String,
    /// Attente de ce verrou.
    patience: Duration,
}

impl Desk<Real> {
    /// Celui de l'utilisateur. Un seul fichier, même après un redémarrage du PC : le masquage automatique est à lui.
    pub fn of_the_user() -> Result<Desk<Real>, String> {
        let file = folders::local().map_err(|e| e.to_string())?.join("barres.json");
        Ok(Desk { desktop: Real(taskbar::WINDOWS), file, lock: LOCK.into(), patience: PATIENCE })
    }
}

impl<D: Desktop> Desk<D> {
    /// Commence une session : répare d'abord la précédente si elle a mal fini, puis écrit l'état actuel au nom de `owner`.
    /// Rien n'est encore masqué. En cas d'erreur, rien n'a été perdu.
    pub fn begin(&self, owner: &str) -> Result<Saved, String> {
        self.alone(|| {
            if !matches!(self.kept(), Kept::Nothing) && self.restore_now(None) != Restored::Done {
                return Err("le bureau d'une session précédente n'a pas pu être rendu".into());
            }
            let now = self.desktop.read();
            if now.bars.is_empty() {
                return Err("aucune barre des tâches : l'Explorateur Windows est-il lancé ?".into());
            }
            let saved = Saved::begin(owner, &now);
            self.write(&saved)?;
            Ok(saved)
        })
        .unwrap_or_else(|| Err("un autre programme d'Azuria s'occupe du bureau".into()))
    }

    /// Cache les barres et libère leur place. Sans effet si c'est déjà fait. Rend le délai après lequel rappeler, s'il reste
    /// quelque chose à faire. Si l'état n'est plus à `owner`, un gardien ou le secours manuel a rendu le bureau : rien n'est
    /// caché, et c'est une erreur.
    pub fn hide(&self, owner: &str) -> Result<Option<Duration>, String> {
        self.alone(|| {
            if !matches!(self.kept(), Kept::Saved(kept) if kept.owner == owner) {
                return Err("le bureau a été rendu par un autre programme".into());
            }
            let later = self.desktop.unsettled();
            // Le réglage d'abord, puis les barres, une fois hors de l'écran.
            for _ in 0..2 {
                for action in hide(&self.desktop.read(), later.is_zero()) {
                    self.desktop.apply(&action);
                }
            }
            Ok(Some(later).filter(|later| !later.is_zero()))
        })
        .unwrap_or(Ok(Some(self.patience))) // occupé : quelqu'un rend le bureau ; la prochaine lecture dira si c'est le nôtre
    }

    /// Rend le bureau d'avant. Avec `owner`, seulement si l'état est à lui ; sans, quel qu'il soit, et toutes les barres
    /// s'il est perdu ou illisible.
    pub fn restore(&self, owner: Option<&str>) -> Restored {
        self.alone(|| self.restore_now(owner)).unwrap_or(Restored::NotYet)
    }

    /// Comme [`Desk::restore`], en réessayant : l'Explorateur peut être en train de redémarrer.
    pub fn restore_within(&self, owner: Option<&str>, within: Duration) -> Restored {
        let begun = Instant::now();
        loop {
            let done = self.restore(owner);
            if done != Restored::NotYet || begun.elapsed() >= within {
                return done;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn restore_now(&self, owner: Option<&str>) -> Restored {
        let saved = match self.kept() {
            Kept::Saved(saved) if owner.is_some_and(|owner| owner != saved.owner) => return Restored::NotOurs,
            Kept::Nothing if owner.is_some() => return Restored::NotOurs,
            Kept::Saved(saved) => Some(saved),
            Kept::Nothing | Kept::Unreadable => None,
        };
        let begun = Instant::now();
        let mut look_again = owner.is_some() && saved.as_ref().is_some_and(Saved::had_hidden_bars);
        loop {
            let now = self.desktop.read();
            if now.bars.is_empty() {
                return Restored::NotYet;
            }
            let todo = give_back(saved.as_ref(), &now, owner.is_some());
            if todo.is_empty() {
                if !std::mem::take(&mut look_again) {
                    break;
                }
                std::thread::sleep(ECHO);
                continue;
            }
            if begun.elapsed() >= OBEY {
                return Restored::NotYet;
            }
            for action in &todo {
                self.desktop.apply(action);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        match std::fs::remove_file(&self.file) {
            Err(error) if error.kind() != ErrorKind::NotFound => Restored::NotYet,
            _ => Restored::Done,
        }
    }

    fn kept(&self) -> Kept {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => Saved::parse(&text).map_or(Kept::Unreadable, Kept::Saved),
            Err(error) if error.kind() == ErrorKind::NotFound => Kept::Nothing,
            Err(_) => Kept::Unreadable,
        }
    }

    /// Par renommage : jamais un fichier à moitié écrit.
    fn write(&self, saved: &Saved) -> Result<(), String> {
        let text = |error: std::io::Error| format!("état du bureau impossible à écrire : {error}");
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder).map_err(text)?;
        }
        let new = self.file.with_extension("nouveau");
        std::fs::write(&new, saved.to_json()).map_err(text)?;
        std::fs::rename(&new, &self.file).map_err(text)
    }

    fn alone<T>(&self, work: impl FnOnce() -> T) -> Option<T> {
        session::alone(&self.lock, self.patience, work).ok().flatten()
    }
}

#[cfg(test)]
mod tests;
