//! La session : les barres des tâches de Windows sont masquées tant qu'Azuria vit, et rendues quoi qu'il arrive.
//!
//! Rien n'est masqué sans deux gardiens prêts, raccourci de secours compris. Un gardien qui meurt est remplacé ; s'il ne
//! peut pas l'être, les barres sont rendues, et Azuria continue avec elles.

use azuria_platform::guard::{self, Role};
use azuria_platform::session::{Event, Listener, Stop};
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
                eprintln!("azuria: barres des tâches rendues : {error}");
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
        let listener = Listener::new(taskbar::WINDOWS).map_err(text)?;
        let desk = Desk::of_the_user()?;
        let owner = process::identity().map_err(text)?;
        desk.begin(&owner)?;
        // À partir d'ici, tout retour rend le bureau.
        let mut held = Held { desk, owner, listener, program, guards: Vec::new() };
        for role in ROLES {
            held.guards.push(guard::launch(&held.program, role, &held.owner)?);
        }
        Ok(held)
    }

    fn hide(&self) -> Result<(), String> {
        if let Some(later) = self.desk.hide(&self.owner)? {
            self.listener.wake(later);
        }
        Ok(())
    }

    fn watch(&mut self) -> Result<(), String> {
        self.hide()?;
        let mut replaced = Vec::new();
        loop {
            match self.listener.next(&self.guards).map_err(|e| e.to_string())? {
                Event::Stop => return Ok(()),
                Event::Bars => self.hide()?,
                Event::Gone(index) => {
                    replaced.retain(|at: &Instant| at.elapsed() < Duration::from_secs(60));
                    if replaced.len() == REPLACEMENTS {
                        return Err("les gardiens sont arrêtés à répétition".into());
                    }
                    replaced.push(Instant::now());
                    self.guards[index] = guard::launch(&self.program, ROLES[index], &self.owner)?;
                }
            }
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.desk.restore_within(Some(&self.owner), Duration::from_secs(2)) == Restored::NotYet {
            eprintln!("azuria: barres des tâches pas encore rendues : les gardiens continuent");
        }
    }
}
