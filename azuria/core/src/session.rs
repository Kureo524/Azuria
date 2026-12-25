//! La session : ce qu'Azuria change aux barres des tâches de Windows, et comment elles sont rendues.
//!
//! Deux gestes. Les barres sont cachées ; et le masquage automatique, réglage officiel de Windows, laisse leur place aux
//! fenêtres maximisées. Forcer cette place soi-même est exclu : l'Explorateur la reprend, et la dispute l'a bloqué
//! plusieurs minutes (essais du 25 décembre 2026).
//!
//! Rien ici ne touche à Windows : on part de ce qu'il montre, et on obtient ce qu'il faut faire. Une fois fait, la même
//! question ne donne plus rien : c'est ainsi que l'appelant vérifie. Dans le doute, une barre est visible.

use serde_json::{Value, json};

/// Les barres, telles que Windows les montre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taskbars {
    /// Le réglage de Windows, le même pour toutes.
    pub auto_hide: bool,
    /// La principale d'abord : quand elle disparaît, l'Explorateur remontre les autres. Vide : pas d'Explorateur.
    pub bars: Vec<Bar>,
}

/// Une barre, sous le nom que lui donne la plateforme : la principale, ou son écran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub name: String,
    pub visible: bool,
}

/// Une chose à faire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Show(String),
    Hide(String),
    AutoHide(bool),
}

/// Les barres d'avant, gardées sur le disque tant qu'elles ne sont pas rendues.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// L'Azuria à qui cet état appartient.
    pub owner: String,
    auto_hide: bool,
    /// Les barres déjà cachées avant Azuria, par un autre moyen.
    hidden: Vec<String>,
}

impl Saved {
    /// Au moment où Azuria commence, avant tout changement.
    pub fn begin(owner: &str, now: &Taskbars) -> Saved {
        let hidden = now.bars.iter().filter(|bar| !bar.visible).map(|bar| bar.name.clone()).collect();
        Saved { owner: owner.into(), auto_hide: now.auto_hide, hidden }
    }

    /// Une barre était déjà cachée : l'Explorateur la remontrera un peu après la principale, il faudra regarder à nouveau.
    pub fn had_hidden_bars(&self) -> bool {
        !self.hidden.is_empty()
    }

    pub fn to_json(&self) -> String {
        json!({ "owner": self.owner, "autoHide": self.auto_hide, "hidden": self.hidden }).to_string()
    }

    /// `None` : illisible, même en partie.
    pub fn parse(text: &str) -> Option<Saved> {
        let value: Value = serde_json::from_str(text).ok()?;
        let hidden = value.get("hidden")?.as_array()?.iter().map(|screen| screen.as_str().map(Into::into));
        Some(Saved {
            owner: value.get("owner")?.as_str()?.into(),
            auto_hide: value.get("autoHide")?.as_bool()?,
            hidden: hidden.collect::<Option<_>>()?,
        })
    }
}

/// Ce qui manque pour que les barres soient cachées et leur place libre.
///
/// `settled` : l'Explorateur a fini de démarrer. Avant, il va enregistrer le masquage automatique dans les réglages de
/// l'utilisateur : il doit y trouver le sien, même si le précédent Explorateur a enregistré le nôtre en se fermant.
///
/// Le masquage automatique seul, d'abord : l'Explorateur fait glisser ses barres, et remontre celle qu'on cache en route.
pub fn hide(saved: &Saved, now: &Taskbars, settled: bool) -> Vec<Action> {
    let auto_hide = settled || saved.auto_hide;
    if now.auto_hide != auto_hide && !now.bars.is_empty() {
        return vec![Action::AutoHide(auto_hide)];
    }
    now.bars.iter().filter(|bar| bar.visible).map(|bar| Action::Hide(bar.name.clone())).collect()
}

/// Ce qui manque pour que les barres d'avant soient rendues. Sans état gardé, ou s'il est illisible : toutes, sans masquage
/// automatique. `same_session` : l'état est celui de l'Azuria qui finit. Sinon il peut être vieux, et rien n'est caché.
pub fn give_back(saved: Option<&Saved>, now: &Taskbars, same_session: bool) -> Vec<Action> {
    let hidden = |bar: &&Bar| saved.is_some_and(|saved| saved.hidden.contains(&bar.name));
    let shown = now.bars.iter().filter(|bar| !bar.visible && !hidden(bar)).map(|bar| Action::Show(bar.name.clone()));
    let auto_hide = saved.is_some_and(|saved| saved.auto_hide);
    let place = (now.auto_hide != auto_hide && !now.bars.is_empty()).then_some(Action::AutoHide(auto_hide));
    // L'Explorateur les a remontrées avec la principale.
    let again = now.bars.iter().filter(|bar| same_session && bar.visible && hidden(bar));
    // Les barres d'abord : si la suite échoue, elles sont là.
    shown.chain(place).chain(again.map(|bar| Action::Hide(bar.name.clone()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(auto_hide: bool, visible: &[bool]) -> Taskbars {
        let bar = |(i, visible): (usize, &bool)| Bar { name: format!("{}", i + 1), visible: *visible };
        Taskbars { auto_hide, bars: visible.iter().enumerate().map(bar).collect() }
    }

    /// Un Windows qui obéit.
    fn apply(now: &mut Taskbars, actions: Vec<Action>) {
        for action in actions {
            match action {
                Action::AutoHide(on) => now.auto_hide = on,
                Action::Show(ref screen) | Action::Hide(ref screen) => {
                    let bar = now.bars.iter_mut().find(|bar| bar.name == *screen).unwrap();
                    bar.visible = matches!(action, Action::Show(_));
                }
            }
        }
    }

    fn session(before: Taskbars) -> (Saved, Taskbars) {
        let (saved, mut now) = (Saved::begin("a", &before), before);
        for _ in 0..2 {
            let todo = hide(&saved, &now, true);
            apply(&mut now, todo);
        }
        assert_eq!(hide(&saved, &now, true), [], "rien à refaire une fois fait");
        assert!(now.auto_hide && now.bars.iter().all(|bar| !bar.visible));
        (saved, now)
    }

    fn restored(saved: Option<&Saved>, mut now: Taskbars) -> Taskbars {
        let todo = give_back(saved, &now, true);
        apply(&mut now, todo);
        assert_eq!(give_back(saved, &now, true), [], "rien à refaire une fois rendu");
        now
    }

    #[test]
    fn whatever_the_user_had_comes_back() {
        for before in [
            bars(false, &[true, true, true]),
            bars(true, &[true, true]),   // masquage automatique choisi par l'utilisateur
            bars(false, &[true, false]), // une barre déjà cachée par un autre moyen
            bars(true, &[false]),
        ] {
            let (saved, now) = session(before.clone());
            assert_eq!(restored(Some(&saved), now), before);
        }
    }

    #[test]
    fn the_place_goes_first_then_the_main_bar_and_the_bars_return_first() {
        let before = bars(false, &[true, true]);
        let (saved, now) = session(before.clone());
        assert_eq!(hide(&saved, &before, true), [Action::AutoHide(true)], "seul : les barres glissent");
        let hiding = hide(&saved, &Taskbars { auto_hide: true, ..before.clone() }, true);
        assert_eq!(hiding, [Action::Hide("1".into()), Action::Hide("2".into())]);
        let back = [Action::Show("1".into()), Action::Show("2".into()), Action::AutoHide(false)];
        assert_eq!(give_back(Some(&saved), &now, true), back);
    }

    #[test]
    fn the_setting_waits_for_an_explorer_that_has_started() {
        let mine = Saved::begin("a", &bars(false, &[true]));
        assert_eq!(hide(&mine, &bars(false, &[true]), false), [Action::Hide("1".into())]);
        // Le précédent Explorateur, fermé proprement, a enregistré notre réglage : le sien est rendu d'abord.
        assert_eq!(hide(&mine, &bars(true, &[true]), false), [Action::AutoHide(false)]);
        assert_eq!(hide(&mine, &bars(true, &[true]), true), [Action::Hide("1".into())]);
        // Un utilisateur qui l'avait choisi le garde.
        let theirs = Saved::begin("a", &bars(true, &[true]));
        assert_eq!(hide(&theirs, &bars(true, &[true]), false), [Action::Hide("1".into())]);
    }

    #[test]
    fn without_an_explorer_there_is_nothing_to_do() {
        assert_eq!(hide(&Saved::begin("a", &bars(false, &[])), &bars(false, &[]), true), []);
        assert_eq!(give_back(None, &bars(true, &[]), true), []);
    }

    #[test]
    fn a_bar_shown_again_or_new_is_hidden_and_given_back() {
        let (saved, mut now) = session(bars(false, &[true]));
        now = Taskbars { auto_hide: now.auto_hide, ..bars(false, &[false, true]) }; // un écran de plus
        assert_eq!(hide(&saved, &now, true), [Action::Hide("2".into())]);
        let todo = hide(&saved, &now, true);
        apply(&mut now, todo);
        assert_eq!(restored(Some(&saved), now), bars(false, &[true, true]));
    }

    #[test]
    fn a_bar_hidden_before_is_hidden_again_but_never_from_an_old_state() {
        let saved = Saved::begin("a", &bars(false, &[true, false]));
        let now = bars(false, &[true, true]); // l'Explorateur a remontré la seconde avec la principale
        assert_eq!(give_back(Some(&saved), &now, true), [Action::Hide("2".into())]);
        assert_eq!(give_back(Some(&saved), &now, false), []);
    }

    #[test]
    fn without_a_state_every_bar_is_shown_and_stays() {
        assert_eq!(restored(None, bars(true, &[false, false])), bars(false, &[true, true]));
    }

    #[test]
    fn the_state_survives_the_disk_and_a_damaged_one_is_refused() {
        let saved = Saved::begin("12-ab", &bars(true, &[true, false]));
        let text = saved.to_json();
        assert_eq!(Saved::parse(&text), Some(saved));
        for end in 0..text.len() {
            assert_eq!(Saved::parse(&text[..end]), None, "coupé à {end}");
        }
        assert_eq!(Saved::parse(&text.replace("true", "1")), None);
        assert_eq!(Saved::parse(&text.replace("[\"2\"]", "[2]")), None);
    }
}
