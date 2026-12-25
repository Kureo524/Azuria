//! L'état sur le disque, avec un Windows simulé : les vraies barres ne bougent pas.

use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone)]
struct Fake {
    now: Rc<RefCell<Taskbars>>,
    obeys: Rc<Cell<bool>>,
    unsettled: Rc<Cell<Duration>>,
}

impl Desktop for Fake {
    fn read(&self) -> Taskbars {
        self.now.borrow().clone()
    }

    fn apply(&self, action: &Action) {
        if !self.obeys.get() {
            return;
        }
        let now = &mut *self.now.borrow_mut();
        match action {
            Action::Show(_) => now.bars[0].visible = true,
            Action::Hide(_) => now.bars[0].visible = false,
            Action::AutoHide(on) => now.auto_hide = *on,
        }
    }

    fn unsettled(&self) -> Duration {
        self.unsettled.get()
    }
}

struct Place {
    fake: Fake,
    desk: Desk<Fake>,
}

impl Place {
    fn new(name: &str) -> Place {
        let name = format!("azuria-test-bureau-{name}-{}", std::process::id());
        let now = Taskbars { auto_hide: false, bars: vec![Bar { screen: "1".into(), visible: true }] };
        let fake = Fake { now: Rc::new(RefCell::new(now)), obeys: Rc::new(Cell::new(true)), unsettled: Rc::default() };
        let file = std::env::temp_dir().join(&name).join("barres.json");
        Place { desk: Desk { desktop: fake.clone(), file, lock: name, patience: Duration::from_millis(200) }, fake }
    }

    fn hidden(&self) -> bool {
        let now = self.fake.now.borrow();
        assert_eq!(now.auto_hide, !now.bars[0].visible, "la barre et sa place vont ensemble : {now:?}");
        now.auto_hide
    }

    fn started(name: &str, owner: &str) -> Place {
        let place = Place::new(name);
        place.desk.begin(owner).unwrap();
        assert!(!place.hidden(), "commencer ne cache rien");
        assert_eq!(place.desk.hide(owner), Ok(None));
        assert!(place.hidden());
        place
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.desk.file.parent().unwrap());
    }
}

#[test]
fn a_session_gives_the_desktop_back_once() {
    let place = Place::started("once", "a");
    assert_eq!(place.desk.restore(Some("a")), Restored::Done);
    assert!(!place.hidden() && !place.desk.file.exists());
    assert_eq!(place.desk.restore(Some("a")), Restored::NotOurs, "le gardien arrive après : rien à faire");
}

#[test]
fn the_guard_of_a_dead_azuria_leaves_the_next_session_alone() {
    let place = Place::started("next", "a");
    place.desk.begin("b").unwrap();
    assert!(!place.hidden(), "la suivante répare d'abord");
    place.desk.hide("b").unwrap();
    assert_eq!(place.desk.restore(Some("a")), Restored::NotOurs);
    assert!(place.hidden());
    assert_eq!(place.desk.restore(Some("b")), Restored::Done);
    assert!(!place.hidden(), "l'état d'avant vient du fichier, pas du bureau masqué");
}

#[test]
fn nothing_is_hidden_again_once_someone_gave_the_desktop_back() {
    let place = Place::started("given", "a");
    assert_eq!(place.desk.restore(None), Restored::Done);
    assert!(place.desk.hide("a").is_err());
    assert!(!place.hidden());
}

#[test]
fn the_state_is_kept_while_windows_does_not_obey() {
    let place = Place::started("deaf", "a");
    place.fake.obeys.set(false);
    assert_eq!(place.desk.restore(Some("a")), Restored::NotYet);
    assert!(place.desk.begin("b").is_err(), "pas de nouvelle session par-dessus un état non rendu");
    assert!(place.desk.file.exists());
    place.fake.obeys.set(true);
    assert_eq!(place.desk.restore_within(Some("a"), Duration::from_secs(1)), Restored::Done);
    assert!(!place.hidden());
}

#[test]
fn without_an_explorer_the_state_waits_for_it() {
    let place = Place::started("absent", "a");
    let bars = std::mem::take(&mut place.fake.now.borrow_mut().bars);
    assert_eq!(place.desk.restore(Some("a")), Restored::NotYet);
    place.fake.now.borrow_mut().bars = bars;
    assert_eq!(place.desk.restore(Some("a")), Restored::Done);
    place.fake.now.borrow_mut().bars.clear();
    assert!(place.desk.begin("b").is_err(), "rien à retenir : la suite croirait que tout était visible");
}

#[test]
fn a_damaged_or_missing_state_shows_every_bar() {
    let place = Place::started("damaged", "a");
    std::fs::write(&place.desk.file, "{\"owner\":\"a\"").unwrap();
    assert_eq!(place.desk.restore(Some("a")), Restored::Done);
    assert!(!place.hidden() && !place.desk.file.exists());
    *place.fake.now.borrow_mut() = Taskbars { auto_hide: true, bars: vec![Bar { screen: "1".into(), visible: false }] };
    assert_eq!(place.desk.restore(None), Restored::Done, "secours manuel sans fichier");
    assert!(!place.hidden());
}

#[test]
fn the_setting_waits_for_the_explorer_and_the_call_is_to_be_repeated() {
    let place = Place::new("young");
    place.desk.begin("a").unwrap();
    place.fake.unsettled.set(Duration::from_secs(7));
    assert_eq!(place.desk.hide("a"), Ok(Some(Duration::from_secs(7))));
    let now = place.fake.read();
    assert!(!now.auto_hide && !now.bars[0].visible, "la barre est déjà cachée, le réglage attend");
    place.fake.unsettled.set(Duration::ZERO);
    assert_eq!(place.desk.hide("a"), Ok(None));
    assert!(place.hidden());
}

#[test]
fn a_busy_desktop_is_left_alone() {
    let place = Place::started("busy", "a");
    let (lock, file) = (place.desk.lock.clone(), place.desk.file.clone());
    let before = std::fs::read_to_string(&file).unwrap();
    let (held, wait) = std::sync::mpsc::channel();
    let (free, release) = std::sync::mpsc::channel();
    let holder = std::thread::spawn(move || {
        session::alone(&lock, Duration::from_secs(1), || {
            held.send(()).unwrap();
            release.recv().unwrap();
        })
        .unwrap()
    });
    wait.recv().unwrap();
    assert_eq!(place.desk.restore(Some("a")), Restored::NotYet);
    assert!(place.desk.begin("b").is_err());
    assert_eq!(place.desk.hide("a"), Ok(Some(place.desk.patience)), "à refaire plus tard");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    free.send(()).unwrap();
    holder.join().unwrap();
}

#[test]
fn a_state_that_cannot_be_written_hides_nothing() {
    let place = Place::new("unwritable");
    std::fs::write(place.desk.file.parent().unwrap(), "un fichier à la place du dossier").unwrap();
    assert!(place.desk.begin("a").is_err());
    assert!(!place.hidden());
    std::fs::remove_file(place.desk.file.parent().unwrap()).unwrap();
}
