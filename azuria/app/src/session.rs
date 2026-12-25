//! La session : les barres des tâches de Windows sont masquées tant qu'Azuria vit, et rendues quoi qu'il arrive.
//!
//! Rien n'est masqué sans deux gardiens prêts, raccourci de secours compris. Un gardien qui meurt est remplacé ; s'il ne
//! peut pas l'être, les barres sont rendues, et Azuria continue avec elles.

use azuria_platform::guard::{self, Role};
use azuria_platform::session::{Event, Listener, Stop, end_first};
use azuria_platform::{process, taskbar};
use azuria_recovery::{Desk, PROGRAM, Real, Restored};
use std::os::windows::io::OwnedHandle;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const ROLES: [Role; 2] = [Role::Rescue, Role::Relief];
/// Plus de remplacements que cela en une minute : quelque chose arrête les gardiens, insister ne protège personne.
const REPLACEMENTS: usize = 5;
/// Plus de gestes que cela en une minute : un autre programme remontre les barres, ou l'Explorateur n'obéit pas.
const GESTURES: usize = 40;
const MINUTE: Duration = Duration::from_secs(60);

/// Le fil de la session.
pub struct Session {
    thread: JoinHandle<()>,
    stop: Stop,
}

impl Session {
    /// Prépare tout, puis masque les barres. En cas d'erreur, elles sont restées en place.
    pub fn start() -> Result<Session, String> {
        let (ready, started) = channel();
        let work = move || {
            let mut held = match Held::new() {
                Ok(held) => held,
                Err(error) => {
                    let _ = ready.send(Err(error));
                    return;
                }
            };
            let _ = ready.send(Ok(held.listener.stop()));
            if let Err(error) = held.watch() {
                eprintln!("azuria: les barres des tâches ne sont plus masquées : {error}");
                held.release();
            }
        };
        let thread = std::thread::Builder::new().name("session".into()).spawn(work).map_err(|e| e.to_string())?;
        let stop = started.recv().unwrap_or_else(|_| Err("panique du fil de la session".into()))?;
        Ok(Session { thread, stop })
    }

    /// Rend le bureau et attend que ce soit fait.
    pub fn finish(self) {
        self.stop.stop();
        if self.thread.join().is_err() {
            eprintln!("azuria: panique du fil de la session");
        }
    }
}

/// Un bureau commencé. Il est rendu quand la valeur disparaît, panique comprise ; sinon, les gardiens le rendent.
struct Held {
    desk: Desk<Real>,
    owner: String,
    listener: Listener,
    program: PathBuf,
    guards: Vec<OwnedHandle>,
}

impl Held {
    fn new() -> Result<Held, String> {
        let text = |error: azuria_platform::instance::Error| error.to_string();
        let program = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(PROGRAM);
        let desk = Desk::of_the_user()?;
        let owner = process::identity().map_err(text)?;
        let mine = owner.clone();
        let ending = move || {
            if let Ok(desk) = Desk::of_the_user() {
                desk.restore_within(Some(&mine), Duration::from_secs(2));
            }
        };
        end_first().map_err(text)?;
        let listener = Listener::new(taskbar::WINDOWS, ending).map_err(text)?;
        desk.begin(&owner)?;
        // À partir d'ici, tout retour rend le bureau.
        let mut held = Held { desk, owner, listener, program, guards: Vec::new() };
        for role in ROLES {
            held.guards.push(guard::launch(&held.program, role, &held.owner)?);
        }
        Ok(held)
    }

    fn watch(&mut self) -> Result<(), String> {
        let (mut gestures, mut replaced) = (Vec::new(), Vec::new());
        let mut event = Event::Bars;
        loop {
            match event {
                Event::Stop => return Ok(()),
                Event::Bars => {
                    let hidden = self.desk.hide(&self.owner)?;
                    if hidden.acted && !allowed(&mut gestures, GESTURES) {
                        return Err("un autre programme les remontre sans cesse, ou l'Explorateur ne répond pas".into());
                    }
                    if let Some(later) = hidden.again {
                        self.listener.wake(later);
                    }
                }
                Event::Gone(index) => {
                    if !allowed(&mut replaced, REPLACEMENTS) {
                        return Err("les gardiens sont arrêtés à répétition".into());
                    }
                    self.guards[index] = guard::launch(&self.program, ROLES[index], &self.owner)?;
                }
            }
            event = self.listener.next(&self.guards).map_err(|e| e.to_string())?;
        }
    }

    /// Rend le bureau alors qu'Azuria continue : les gardiens, eux, attendent sa fin. Insiste jusqu'à y arriver.
    fn release(&mut self) {
        while self.desk.restore_within(Some(&self.owner), Duration::from_secs(2)) == Restored::NotYet {
            self.listener.wake(Duration::from_secs(5));
            if !matches!(self.listener.next(&[]), Ok(Event::Bars)) {
                return;
            }
        }
    }
}

/// Note un geste de plus ; faux s'il y en a eu trop dans la dernière minute.
fn allowed(done: &mut Vec<Instant>, most: usize) -> bool {
    done.retain(|at| at.elapsed() < MINUTE);
    done.push(Instant::now());
    done.len() <= most
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.desk.restore_within(Some(&self.owner), Duration::from_secs(2)) == Restored::NotYet {
            eprintln!("azuria: barres des tâches pas encore rendues : les gardiens continuent");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Instant, MINUTE, allowed};

    #[test]
    fn a_dispute_is_given_up_but_old_gestures_are_forgotten() {
        let mut done = Vec::new();
        assert!((0..3).all(|_| allowed(&mut done, 3)));
        assert!(!allowed(&mut done, 3));
        if let Some(old) = Instant::now().checked_sub(MINUTE) {
            done.fill(old);
            assert!(allowed(&mut done, 3));
        }
    }
}
