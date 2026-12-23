//! Le cadre d'Azuria : quatre bandes par écran, posées une fois, effacées quand une fenêtre couvre l'écran.
//!
//! Le cœur dit où et quoi, la plateforme pose et prévient. Rien ne tourne au repos : ce fil dort jusqu'au prochain
//! événement de Windows.

use azuria_core::frame::{Look, Rect, Screen, Window, changes, covered, paint};
use azuria_core::tokens::Tokens;
use azuria_platform::desktop::{self, Event, Stop, Watcher};
use azuria_platform::overlay::Overlay;
use azuria_platform::{screens, windows};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;

/// Le fil du cadre.
pub struct Frame {
    thread: JoinHandle<Result<(), String>>,
    stop: Stop,
}

impl Frame {
    /// Pose le cadre. `ended` est appelé quand le fil s'arrête, quelle qu'en soit la raison, panique comprise.
    pub fn start(ended: fn()) -> Result<Frame, String> {
        let look =
            Look::from_tokens(&Tokens::parse(azuria_bridge::SHIPPED_TOKENS)?).ok_or("jetons du cadre absents")?;
        let (ready, started) = channel();
        let work = move || {
            let _ended = OnDrop(ended);
            let mut desk = Desk { look, screens: Vec::new(), frames: Vec::new() };
            let ready = move |stop| _ = ready.send(stop);
            desktop::run(ready, |event, watcher| desk.update(event, watcher)).map_err(|e| e.to_string())
        };
        let thread = std::thread::Builder::new().name("cadre".into()).spawn(work).map_err(|e| e.to_string())?;
        match started.recv() {
            Ok(stop) => Ok(Frame { thread, stop }),
            Err(_) => Err(joined(thread).err().unwrap_or_else(|| "arrêté avant d'avoir commencé".into())),
        }
    }

    /// Retire le cadre et attend la fin de son fil.
    pub fn finish(self) -> Result<(), String> {
        self.stop.stop();
        joined(self.thread)
    }
}

fn joined(thread: JoinHandle<Result<(), String>>) -> Result<(), String> {
    thread.join().unwrap_or_else(|_| Err("panique du fil du cadre".into()))
}

struct OnDrop(fn());

impl Drop for OnDrop {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Les écrans connus et leurs cadres.
struct Desk {
    look: Look,
    screens: Vec<Screen>,
    /// Un écran trop petit, ou dont la pose a échoué, n'a pas de bandes.
    frames: Vec<Placed>,
}

/// Le cadre d'un écran.
struct Placed {
    screen: String,
    bands: Vec<Overlay>,
    /// Dernier état appliqué ; `None` : à appliquer de nouveau.
    visible: Option<bool>,
}

impl Desk {
    fn update(&mut self, event: Event, watcher: &mut Watcher) {
        if event == Event::Screens {
            match screens::list() {
                Ok(found) => self.rebuild(found.into_iter().map(screen).collect()),
                // Les cadres en place restent ; Windows annonce la suite du changement.
                Err(error) => eprintln!("azuria: écrans illisibles : {error}"),
            }
            // Windows a pu déplacer aussi les bandes des écrans qui n'ont pas changé.
            self.frames.iter_mut().for_each(|frame| frame.visible = None);
        }
        let open = windows::list();
        let mut followed: Vec<u32> = windows::active_process().into_iter().collect();
        let seen: Vec<(Window, u32)> = open.iter().map(|w| (window(w), w.process)).collect();
        for screen in &self.screens {
            let over: Vec<&(Window, u32)> = seen.iter().filter(|(w, _)| covered(screen, &[*w])).collect();
            followed.extend(over.iter().map(|(_, process)| *process));
            // Seulement si l'état change : remettre une bande au premier plan la ferait passer devant un menu ouvert.
            let visible = Some(over.is_empty());
            for frame in self.frames.iter_mut().filter(|f| f.screen == screen.id && f.visible != visible) {
                frame.visible = visible;
                for band in &frame.bands {
                    if let Err(error) = band.show(over.is_empty()) {
                        eprintln!("azuria: cadre de {} : {error}", screen.id);
                    }
                }
            }
        }
        watcher.follow(&followed);
    }

    fn rebuild(&mut self, now: Vec<Screen>) {
        let found = changes(&self.screens, &now);
        let gone = |id: &String| found.removed.contains(id) || found.moved.iter().any(|s| s.id == *id);
        self.frames.retain(|frame| !gone(&frame.screen));
        self.screens = now;
        for screen in found.added.iter().chain(&found.moved) {
            let bands = paint(screen, self.look).into_iter().flatten();
            let built: Result<Vec<Overlay>, _> = bands.map(|b| Overlay::new(tuple(b.place), &b.pixels)).collect();
            match built {
                Ok(bands) => self.frames.push(Placed { screen: screen.id.clone(), bands, visible: None }),
                Err(error) => {
                    eprintln!("azuria: cadre impossible sur {} : {error}", screen.id);
                    self.screens.retain(|s| s.id != screen.id); // nouvel essai au prochain changement
                }
            }
        }
    }
}

fn rect((left, top, right, bottom): (i32, i32, i32, i32)) -> Rect {
    Rect { left, top, right, bottom }
}

fn tuple(r: Rect) -> (i32, i32, i32, i32) {
    (r.left, r.top, r.right, r.bottom)
}

fn screen(m: screens::Monitor) -> Screen {
    Screen { id: m.id, bounds: rect(m.bounds), scale: m.scale, primary: m.primary }
}

fn window(w: &windows::Window) -> Window {
    Window { bounds: rect(w.bounds), maximized: w.maximized }
}

#[cfg(test)]
mod tests {
    use super::*;
    use azuria_core::frame::bands;

    /// Hors de tout écran réel : rien ne s'affiche.
    fn screen(id: &str, left: i32, width: i32, height: i32, scale: f64) -> Screen {
        let bounds = Rect { left, top: 20_000, right: left + width, bottom: 20_000 + height };
        Screen { id: id.into(), bounds, scale, primary: false }
    }

    #[test]
    fn plugging_unplugging_and_scaling_rebuild_only_the_right_frames() {
        let look = Look::from_tokens(&Tokens::parse(azuria_bridge::SHIPPED_TOKENS).unwrap()).unwrap();
        let mut desk = Desk { look, screens: Vec::new(), frames: Vec::new() };
        let (a, b) = (screen("a", 20_000, 1920, 1080, 1.25), screen("b", 21_920, 3840, 2160, 3.0));
        let check = |desk: &Desk, expected: &[&Screen]| {
            assert_eq!(desk.frames.len(), expected.len());
            for screen in expected {
                let frame = desk.frames.iter().find(|f| f.screen == screen.id).expect("un cadre par écran");
                let places: Vec<_> = frame.bands.iter().map(|band| band.place().unwrap()).collect();
                assert_eq!(places, bands(screen, look).unwrap().map(tuple), "{}", screen.id);
            }
        };
        desk.rebuild(vec![a.clone()]);
        check(&desk, &[&a]);
        let kept = desk.frames[0].bands[0].id();
        desk.rebuild(vec![a.clone(), b.clone()]); // branché
        check(&desk, &[&a, &b]);
        assert_eq!(desk.frames[0].bands[0].id(), kept, "le cadre de l'autre écran n'est pas refait");
        let moved = Screen { scale: 1.0, ..b.clone() };
        desk.rebuild(vec![a.clone(), moved.clone()]); // autre échelle
        check(&desk, &[&a, &moved]);
        desk.rebuild(vec![b.clone()]); // l'un part, l'autre change
        check(&desk, &[&b]);
        desk.rebuild(vec![screen("b", 0, 50, 50, 1.0)]); // trop petit : pas de cadre, pas d'erreur
        assert!(desk.frames.iter().all(|f| f.bands.is_empty()));
        desk.rebuild(Vec::new());
        check(&desk, &[]);
    }
}
