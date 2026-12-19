//! Touche Windows seule et exclusions : logique pure, testée sans Windows.

use serde::Deserialize;

pub const VK_LWIN: u16 = 0x5B;
pub const VK_RWIN: u16 = 0x5C;

/// Ce que le crochet fait de l'événement courant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Laisser passer, sans rien changer. C'est la réponse à tout, sauf un cas.
    Pass,
    /// Relâchement de la touche Windows **seule** : le retenir, envoyer une touche neutre puis le relâchement, et
    /// ouvrir le launcher. Windows voit une combinaison et n'ouvre pas le menu Démarrer.
    OpenLauncher { key: u16 },
}

/// Suit la touche Windows. L'appui n'est jamais retenu : Win+E, Win+R, Win+Maj+S… restent ceux de Windows.
#[derive(Debug, Default)]
pub struct WinKey {
    held: Option<u16>,
    alone: bool,
    down: [u64; 4], // touches enfoncées (un bit par code) : taille fixe, aucune allocation dans le crochet
}

impl WinKey {
    /// Reprend après une pause du crochet : `pressed` dit quelles touches sont enfoncées en ce moment. Seules comptent les
    /// touches dont le crochet verra le relâchement : ni les boutons de souris (1 à 6), ni les codes génériques de Maj,
    /// Ctrl et Alt (0x10 à 0x12, le crochet ne reçoit que gauche et droite). Les oublier ici bloquerait « Windows seule ».
    pub fn resume(pressed: impl Fn(u16) -> bool) -> Self {
        let mut k = Self::default();
        let seen_by_hook = |vk: &u16| !matches!(vk, 1..=6 | 0x10..=0x12 | &VK_LWIN | &VK_RWIN);
        (1..255).filter(seen_by_hook).filter(|vk| pressed(*vk)).for_each(|vk| k.set(vk, true));
        // Windows déjà tenue : on n'a pas vu l'appui, son relâchement n'ouvrira donc rien.
        k.held = [VK_LWIN, VK_RWIN].into_iter().find(|vk| pressed(*vk));
        k
    }
    fn set(&mut self, vk: u16, down: bool) {
        let (word, bit) = ((vk as usize & 255) / 64, 1u64 << (vk % 64));
        if down { self.down[word] |= bit } else { self.down[word] &= !bit }
    }
    /// Plus aucune touche enfoncée : moment sûr pour réinstaller le crochet.
    pub fn idle(&self) -> bool {
        self.held.is_none() && self.down == [0; 4]
    }

    /// `ours` : événement envoyé par Azuria lui-même. Les entrées d'autres logiciels (bureau à distance, clavier
    /// virtuel, accessibilité) comptent comme celles de l'utilisateur.
    pub fn on_key(&mut self, vk: u16, down: bool, ours: bool) -> Verdict {
        if ours {
            return Verdict::Pass;
        }
        let is_win = vk == VK_LWIN || vk == VK_RWIN;
        match (is_win, down) {
            (true, true) => {
                match self.held {
                    None => {
                        self.held = Some(vk);
                        self.alone = self.down == [0; 4];
                    }
                    Some(h) if h != vk => self.alone = false, // les deux touches Windows ensemble
                    Some(_) => {}                             // répétition automatique
                }
                Verdict::Pass
            }
            (true, false) => {
                let fire = self.held == Some(vk) && self.alone;
                if self.held == Some(vk) {
                    self.held = None;
                }
                if fire { Verdict::OpenLauncher { key: vk } } else { Verdict::Pass }
            }
            (false, true) => {
                self.alone = false;
                self.set(vk, true);
                Verdict::Pass
            }
            (false, false) => {
                self.set(vk, false);
                Verdict::Pass
            }
        }
    }

}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Touche Windows seule et raccourci de secours.
    Full,
    /// Raccourci de secours seulement (`RegisterHotKey`) : aucun crochet installé.
    ShortcutOnly,
    /// Rien : Azuria n'écoute aucune touche.
    Off,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)] // « while_runing » serait une protection perdue en silence
pub struct Rule {
    pub exe: String,
    pub mode: Mode,
    /// Applique aussi la règle tant que le processus existe, même en arrière-plan.
    #[serde(default)]
    pub while_running: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub default: Mode,
    /// Une application plein écran qui n'a pas de règle.
    pub fullscreen: Mode,
    /// Applications : la règle la plus précise, elle passe avant tout.
    #[serde(default)]
    pub apps: Vec<Rule>,
    /// Profils de jeu.
    #[serde(default)]
    pub games: Vec<Rule>,
}

/// Ce qu'on sait de l'écran et des processus. `None` : Windows n'a pas répondu, on ne sait pas.
pub struct Context<'a> {
    pub foreground: Option<&'a str>,
    pub fullscreen: bool,
    pub running: Option<&'a [String]>,
}

impl Policy {
    pub fn parse(json: &str) -> Result<Self, String> {
        let p: Self = serde_json::from_str(json).map_err(|e| format!("règles de touches invalides : {e}"))?;
        for list in [&p.apps, &p.games] {
            for (i, r) in list.iter().enumerate() {
                if list[..i].iter().any(|o| o.exe.eq_ignore_ascii_case(&r.exe)) {
                    return Err(format!("règles de touches invalides : {} apparaît deux fois", r.exe));
                }
            }
        }
        Ok(p)
    }

    pub fn decide(&self, c: &Context) -> Mode {
        let is = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        // Dans le doute, on s'abstient : un jeu protégé est peut-être là.
        let (Some(running), Some(foreground)) = (c.running, c.foreground) else { return Mode::Off };
        // Un jeu protégé en cours d'exécution l'emporte sur tout : même une règle d'application ne remet pas le crochet.
        let protected = self.games.iter().filter(|r| r.while_running && running.iter().any(|p| is(p, &r.exe)));
        let floor = protected.map(|r| r.mode).max_by_key(|m| *m as u8);
        let here = self
            .apps
            .iter()
            .chain(&self.games)
            .find(|r| is(&r.exe, foreground))
            .map(|r| r.mode)
            .unwrap_or(if c.fullscreen { self.fullscreen } else { self.default });
        // Le mode le plus discret gagne (Full < ShortcutOnly < Off).
        floor.into_iter().chain([here]).max_by_key(|m| *m as u8).unwrap_or(here)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const E: u16 = 0x45;
    const CTRL: u16 = 0xA2;
    const SHIFT: u16 = 0xA0;

    fn play(events: &[(u16, bool)]) -> Vec<u16> {
        let mut k = WinKey::default();
        events
            .iter()
            .filter_map(|(vk, down)| match k.on_key(*vk, *down, false) {
                Verdict::OpenLauncher { key } => Some(key),
                Verdict::Pass => None,
            })
            .collect()
    }

    #[test]
    fn win_alone_opens_on_release_even_after_auto_repeat() {
        assert_eq!(play(&[(VK_LWIN, true), (VK_LWIN, false)]), [VK_LWIN]);
        assert_eq!(play(&[(VK_RWIN, true), (VK_RWIN, true), (VK_RWIN, true), (VK_RWIN, false)]), [VK_RWIN]);
    }

    #[test]
    fn native_combinations_are_never_touched() {
        let cases: &[&[(u16, bool)]] = &[
            &[(VK_LWIN, true), (E, true), (E, false), (VK_LWIN, false)],
            &[(VK_LWIN, true), (E, true), (VK_LWIN, false), (E, false)], // Windows relâché en premier
            &[(VK_LWIN, true), (SHIFT, true), (0x53, true), (0x53, false), (SHIFT, false), (VK_LWIN, false)],
            &[(CTRL, true), (VK_LWIN, true), (VK_LWIN, false), (CTRL, false)], // Ctrl déjà tenu
            &[(E, true), (VK_LWIN, true), (VK_LWIN, false), (E, false)],       // frappe en cours
            &[(VK_LWIN, true), (VK_RWIN, true), (VK_RWIN, false), (VK_LWIN, false)],
        ];
        for c in cases {
            assert!(play(c).is_empty(), "{c:?}");
        }
    }

    #[test]
    fn resuming_never_leaves_the_win_key_dead() {
        // Pour chaque touche tenue à la reprise : une fois relâchée (si le crochet le voit), Windows seule remarche.
        for held in 1..255u16 {
            let mut k = WinKey::resume(|vk| vk == held);
            let reported = !matches!(held, 1..=6 | 0x10..=0x12);
            if reported {
                assert_eq!(k.on_key(held, false, false), Verdict::Pass, "{held:#x}");
            }
            assert!(k.idle(), "{held:#x} reste noté enfoncé");
            k.on_key(VK_LWIN, true, false);
            assert_eq!(k.on_key(VK_LWIN, false, false), Verdict::OpenLauncher { key: VK_LWIN }, "{held:#x}");
        }
    }

    #[test]
    fn each_press_is_judged_on_its_own() {
        let combo_then_alone =
            [(VK_LWIN, true), (E, true), (E, false), (VK_LWIN, false), (VK_LWIN, true), (VK_LWIN, false)];
        assert_eq!(play(&combo_then_alone), [VK_LWIN]);
    }

    #[test]
    fn our_own_events_and_stray_releases_are_ignored() {
        let mut k = WinKey::default();
        assert_eq!(k.on_key(VK_LWIN, true, true), Verdict::Pass);
        assert_eq!(k.on_key(VK_LWIN, false, true), Verdict::Pass);
        assert_eq!(k.on_key(VK_LWIN, false, false), Verdict::Pass); // appui vu par personne
    }

    #[test]
    fn resuming_knows_the_keys_already_held() {
        // Ctrl tenu pendant un changement de fenêtre, puis Windows : ce n'est pas « Windows seule ».
        let mut k = WinKey::resume(|vk| vk == CTRL);
        assert!(!k.idle());
        k.on_key(VK_LWIN, true, false);
        assert_eq!(k.on_key(VK_LWIN, false, false), Verdict::Pass);
        k.on_key(CTRL, false, false);
        assert!(k.idle());
        k.on_key(VK_LWIN, true, false);
        assert_eq!(k.on_key(VK_LWIN, false, false), Verdict::OpenLauncher { key: VK_LWIN });
    }

    fn policy() -> Policy {
        Policy::parse(include_str!("../regles-touches.json")).unwrap()
    }
    fn decide(foreground: &str, fullscreen: bool, running: &[&str]) -> Mode {
        let running: Vec<String> = running.iter().map(|s| s.to_string()).collect();
        policy().decide(&Context { foreground: Some(foreground), fullscreen, running: Some(&running) })
    }

    #[test]
    fn desktop_keeps_the_hook_and_fullscreen_drops_it() {
        assert_eq!(decide("firefox.exe", false, &[]), Mode::Full);
        assert_eq!(decide("jeu-inconnu.exe", true, &[]), Mode::ShortcutOnly);
    }

    #[test]
    fn a_protected_game_removes_the_hook_even_in_the_background() {
        assert_eq!(decide("league of legends.EXE", true, &[]), Mode::Off);
        assert_eq!(decide("firefox.exe", false, &["League of Legends.exe"]), Mode::Off);
        // Dès le client Riot, donc plusieurs secondes avant le jeu : pas de course au démarrage.
        assert_eq!(decide("firefox.exe", false, &["RiotClientServices.exe"]), Mode::ShortcutOnly);
        assert_eq!(decide("vlc.exe", true, &["LeagueClient.exe"]), Mode::ShortcutOnly);
        assert_eq!(decide("mstsc.exe", false, &["VALORANT-Win64-Shipping.exe"]), Mode::Off);
    }

    #[test]
    fn app_rules_override_the_fullscreen_default() {
        assert_eq!(decide("mstsc.exe", true, &[]), Mode::Off);
        assert_eq!(decide("vlc.exe", true, &[]), Mode::Full);
    }

    #[test]
    fn not_knowing_means_no_hook() {
        let none: &[String] = &[];
        for (foreground, running) in [(None, Some(none)), (Some("firefox.exe"), None), (None, None)] {
            assert_eq!(policy().decide(&Context { foreground, fullscreen: false, running }), Mode::Off);
        }
    }

    #[test]
    fn invalid_rules_are_an_error() {
        let rules = |games: &str| Policy::parse(&format!(r#"{{"default":"full","fullscreen":"off","games":[{games}]}}"#));
        assert!(rules(r#"{"exe":"a.exe","mode":"off","while_running":true}"#).is_ok());
        assert!(rules(r#"{"exe":"a.exe","mode":"off","while_runing":true}"#).is_err());
        assert!(rules(r#"{"exe":"a.exe","mode":"off"},{"exe":"A.EXE","mode":"full"}"#).is_err());
        assert!(Policy::parse(r#"{"default":"full"}"#).is_err());
        assert!(Policy::parse(r#"{"default":"full","fullscreen":"nope"}"#).is_err());
        assert!(Policy::parse(r#"{"default":"full","fullscreen":"off","typo":1}"#).is_err());
    }
}
