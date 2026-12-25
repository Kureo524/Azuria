//! L'état sur le disque, avec un Windows simulé : les vraies barres ne bougent pas.

use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Un Explorateur à deux barres, la principale d'abord. Comme le vrai, il remontre l'autre quand la principale revient.
#[derive(Clone)]
struct Fake {
    now: Rc<RefCell<Taskbars>>,
    obeys: Rc<Cell<bool>>,
    answers: Rc<Cell<bool>>,
    unsettled: Rc<Cell<Option<Duration>>>,
    /// L'autre barre reviendra à la seconde lecture : un peu plus tard.
    echo: Rc<Cell<u32>>,
}

impl Desktop for Fake {
    fn read(&self) -> Option<Taskbars> {
        if self.echo.get() == 1
            && let Some(other) = self.now.borrow_mut().bars.get_mut(1)
        {
            other.visible = true;
        }
        self.echo.set(self.echo.get().saturating_sub(1));
        self.answers.get().then(|| self.now.borrow().clone())
    }

    fn apply(&self, action: &Action) {
        if !self.obeys.get() {
            return;
        }
        let mut now = self.now.borrow_mut();
        match action {
            Action::AutoHide(on) => now.auto_hide = *on,
            Action::Show(screen) | Action::Hide(screen) => {
                let visible = matches!(action, Action::Show(_));
                now.bars.iter_mut().find(|bar| bar.name == *screen).unwrap().visible = visible;
                if visible && screen == "1" {
                    self.echo.set(2);
                }
            }
        }
    }

    fn unsettled(&self) -> Option<Duration> {
        self.unsettled.get()
    }
}

fn bars(auto_hide: bool, visible: [bool; 2]) -> Taskbars {
    let bar = |(name, visible): (&str, bool)| Bar { name: name.into(), visible };
    Taskbars { auto_hide, bars: ["1", "2"].into_iter().zip(visible).map(bar).collect() }
}

const DONE: Result<Hidden, String> = Ok(Hidden { acted: true, again: None });
const AGAIN: Result<Hidden, String> = Ok(Hidden { acted: true, again: Some(RETRY) });

struct Place {
    fake: Fake,
    desk: Desk<Fake>,
}

impl Place {
    fn new(name: &str) -> Place {
        let name = format!("azuria-test-bureau-{name}-{}", std::process::id());
        let fake = Fake {
            now: Rc::new(RefCell::new(bars(false, [true, true]))),
            obeys: Rc::new(Cell::new(true)),
            answers: Rc::new(Cell::new(true)),
            unsettled: Rc::new(Cell::new(Some(Duration::ZERO))),
            echo: Rc::default(),
        };
        let file = std::env::temp_dir().join(&name).join("barres.json");
        Place { desk: Desk { desktop: fake.clone(), file, lock: name, patience: Duration::from_millis(200) }, fake }
    }

    fn hidden(&self) -> bool {
        let now = self.fake.now.borrow().clone();
        assert!(now == bars(true, [false; 2]) || now == bars(false, [true; 2]), "tout ou rien : {now:?}");
        now.auto_hide
    }

    fn started(name: &str, owner: &str) -> Place {
        Place::started_from(name, owner, bars(false, [true, true]))
    }

    fn started_from(name: &str, owner: &str, before: Taskbars) -> Place {
        let place = Place::new(name);
        *place.fake.now.borrow_mut() = before.clone();
        place.desk.begin(owner).unwrap();
        assert_eq!(*place.fake.now.borrow(), before, "commencer ne change rien");
        assert_eq!(place.desk.hide(owner), DONE);
        assert_eq!(place.desk.hide(owner), Ok(Hidden { acted: false, again: None }), "déjà fait");
        assert!(place.hidden());
        place
    }
}

#[test]
fn whatever_the_user_had_comes_back_and_a_rescue_after_that_changes_nothing() {
    for (i, before) in
        [bars(true, [true, true]), bars(false, [true, false]), bars(true, [false, true])].iter().enumerate()
    {
        let place = Place::started_from(&format!("before{i}"), "a", before.clone());
        assert_eq!(place.desk.owner().as_deref(), Some("a"));
        assert!(place.desk.pending());
        assert_eq!(place.desk.restore(Some("a")), Restored::Done);
        place.fake.read(); // l'écho de la barre principale, s'il restait à venir
        assert_eq!(*place.fake.now.borrow(), *before);
        assert!(!place.desk.pending() && place.desk.owner().is_none());
    }
    let place = Place::started_from("own-choice", "a", bars(true, [true, true]));
    assert_eq!(place.desk.restore(Some("a")), Restored::Done);
    assert_eq!(place.desk.restore(None), Restored::NotOurs, "son masquage automatique est à lui");
    assert_eq!(*place.fake.now.borrow(), bars(true, [true, true]));
}

#[test]
fn only_the_owner_hides() {
    let place = Place::new("owner");
    place.desk.begin("a").unwrap();
    assert!(place.desk.hide("b").is_err());
    assert!(!place.hidden());
}

#[test]
fn what_windows_did_not_do_is_to_be_repeated() {
    let place = Place::new("retry");
    place.desk.begin("a").unwrap();
    place.fake.obeys.set(false);
    assert_eq!(place.desk.hide("a"), AGAIN);
    place.fake.answers.set(false);
    assert_eq!(place.desk.hide("a"), AGAIN, "l'Explorateur ne répond pas");
    assert_eq!(place.desk.restore(Some("a")), Restored::NotYet);
    place.fake.obeys.set(true);
    place.fake.answers.set(true);
    assert_eq!(place.desk.hide("a"), DONE);
    assert!(place.hidden());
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
    *place.fake.now.borrow_mut() = bars(true, [false, true]);
    assert_eq!(place.desk.restore(None), Restored::Done, "secours manuel sans fichier");
    assert!(!place.hidden());
}

#[test]
fn the_setting_waits_for_the_explorer_and_the_call_is_to_be_repeated() {
    let place = Place::new("young");
    place.desk.begin("a").unwrap();
    let left = Some(Duration::from_secs(7));
    place.fake.unsettled.set(left);
    assert_eq!(place.desk.hide("a"), Ok(Hidden { acted: true, again: left }));
    assert_eq!(*place.fake.now.borrow(), bars(false, [false, false]), "les barres sont cachées, le réglage attend");
    place.fake.unsettled.set(None);
    assert_eq!(
        place.desk.hide("a"),
        Ok(Hidden { acted: false, again: None }),
        "âge inconnu : le réglage reste le sien"
    );
    place.fake.unsettled.set(Some(Duration::ZERO));
    assert_eq!(place.desk.hide("a"), DONE);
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
    assert_eq!(place.desk.hide("a"), AGAIN, "à refaire plus tard");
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
