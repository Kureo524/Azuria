//! Les touches : la touche Windows seule, et ce qu'Azuria a le droit d'écouter selon les programmes présents.
//!
//! Deux moyens, très différents. Ctrl+Alt+Espace est demandé à Windows, qui prévient Azuria : rien n'est écouté. La touche
//! Windows seule n'est possible que par un crochet, qui voit passer chaque touche : c'est une option, désactivée par défaut, et
//! il est retiré dès qu'un jeu protégé ou son client tourne.
//!
//! Dans le doute, pas de crochet.

const LEFT_WIN: u16 = 0x5B;
const RIGHT_WIN: u16 = 0x5C;

/// Ce que le crochet fait de l'événement courant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Laisser passer, sans rien changer : la réponse à tout, sauf un cas.
    Pass,
    /// Relâchement de cette touche Windows, pressée **seule** : le retenir, envoyer une touche sans effet puis le relâchement.
    /// Windows voit une combinaison, et n'ouvre pas le menu Démarrer.
    Alone(u16),
}

/// Suit la touche Windows. Son appui n'est jamais retenu : Win+E, Win+R, Win+Maj+S… restent ceux de Windows.
#[derive(Debug, Default)]
pub struct WinKey {
    held: Option<u16>,
    alone: bool,
    /// Les autres touches enfoncées, un bit par code. Taille fixe : rien n'est alloué pendant une frappe.
    down: [u64; 4],
}

impl WinKey {
    /// Au moment où le crochet est posé : `pressed` dit quelles touches sont déjà enfoncées. Ne comptent que celles dont il
    /// verra le relâchement : ni les boutons de souris (1 à 6), ni les codes communs de Maj, Ctrl et Alt (il ne reçoit que
    /// ceux de gauche et de droite). Les garder rendrait la touche Windows muette.
    pub fn resume(pressed: impl Fn(u16) -> bool) -> WinKey {
        let mut keys = WinKey::default();
        let reported = |key: &u16| !matches!(*key, 1..=6 | 0x10..=0x12 | LEFT_WIN | RIGHT_WIN);
        (1..255).filter(reported).filter(|key| pressed(*key)).for_each(|key| keys.set(key, true));
        // Déjà tenue : son appui n'a pas été vu, son relâchement n'ouvrira rien.
        keys.held = [LEFT_WIN, RIGHT_WIN].into_iter().find(|key| pressed(*key));
        keys
    }

    /// Plus aucune touche enfoncée : le crochet peut être remplacé sans rien perdre.
    pub fn idle(&self) -> bool {
        self.held.is_none() && self.down == [0; 4]
    }

    /// `ours` : événement envoyé par Azuria. Ceux des autres programmes (bureau à distance, clavier à l'écran) comptent comme
    /// ceux de l'utilisateur.
    pub fn on_key(&mut self, key: u16, down: bool, ours: bool) -> Verdict {
        if ours {
            return Verdict::Pass;
        }
        match (key == LEFT_WIN || key == RIGHT_WIN, down) {
            (true, true) => match self.held {
                None => {
                    self.held = Some(key);
                    self.alone = self.down == [0; 4];
                }
                Some(held) if held != key => self.alone = false, // les deux touches Windows ensemble
                Some(_) => {}                                    // répétition automatique
            },
            (true, false) if self.held == Some(key) => {
                self.held = None;
                if self.alone {
                    return Verdict::Alone(key);
                }
            }
            (true, false) => {}
            (false, down) => {
                self.alone &= !down;
                self.set(key, down);
            }
        }
        Verdict::Pass
    }

    fn set(&mut self, key: u16, down: bool) {
        let (word, bit) = (usize::from(key & 255) / 64, 1u64 << (key % 64));
        if down { self.down[word] |= bit } else { self.down[word] &= !bit }
    }
}

/// Ce qu'Azuria écoute. Du plus large au plus discret : en cas de désaccord, le plus discret l'emporte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    /// La touche Windows seule et Ctrl+Alt+Espace.
    Full,
    /// Ctrl+Alt+Espace seulement : aucun crochet.
    Shortcut,
    /// Rien : l'application active reçoit aussi Ctrl+Alt+Espace.
    Off,
}

impl Reach {
    pub fn parse(text: &str) -> Option<Reach> {
        [("full", Reach::Full), ("shortcut", Reach::Shortcut), ("off", Reach::Off)]
            .into_iter()
            .find_map(|(name, reach)| (name == text).then_some(reach))
    }
}

/// Une règle : nom de l'exécutable, et ce qu'Azuria écoute.
pub type Rule = (String, Reach);

/// Riot : aucun crochet dès que son client tourne, donc avant le jeu, et rien du tout pendant la partie.
const PROTECTED: &[&str] = &[
    "RiotClientServices.exe",
    "RiotClientUx.exe",
    "LeagueClient.exe",
    "LeagueClientUx.exe",
    "League of Legends.exe",
    "VALORANT.exe",
    "VALORANT-Win64-Shipping.exe",
];
const SILENT: &[&str] = &["League of Legends.exe", "VALORANT.exe", "VALORANT-Win64-Shipping.exe"];

/// Les règles de l'utilisateur, ajoutées à celles d'Azuria.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// La touche Windows seule est demandée.
    pub windows_key: bool,
    /// Pendant que cette application est active. Remplace la règle d'Azuria pour elle.
    pub apps: Vec<Rule>,
    /// Tant que ce programme tourne, même en arrière-plan. S'ajoute à celles d'Azuria, sans jamais les assouplir.
    pub games: Vec<Rule>,
}

/// Ce que Windows montre. `None` : il n'a pas répondu, ou pas entièrement.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub active: Option<&'a str>,
    /// L'application active couvre tout un écran, comme un jeu ou une vidéo.
    pub fullscreen: bool,
    pub running: Option<&'a [String]>,
}

impl Rules {
    pub fn decide(&self, now: &Context) -> Reach {
        let widest = if self.windows_key { Reach::Full } else { Reach::Shortcut };
        widest.max(self.active(now)).max(self.background(now))
    }

    /// Selon l'application active. Une règle précise passe avant le plein écran : une vidéo n'est pas un jeu.
    fn active(&self, now: &Context) -> Reach {
        let Some(active) = now.active else { return Reach::Shortcut };
        let silent = || SILENT.iter().any(|name| same(name, active)).then_some(Reach::Off);
        let otherwise = if now.fullscreen { Reach::Shortcut } else { Reach::Full };
        strictest(&self.apps, |name| same(name, active)).or_else(silent).unwrap_or(otherwise)
    }

    /// Selon les programmes qui tournent. Liste inconnue ou incomplète : un jeu protégé y est peut-être.
    fn background(&self, now: &Context) -> Reach {
        // Sans la touche Windows ni règle de l'utilisateur, la réponse ne changerait rien.
        if !self.windows_key && self.games.is_empty() {
            return Reach::Full;
        }
        let Some(running) = now.running else { return Reach::Shortcut };
        let runs = |name: &str| running.iter().any(|program| same(program, name));
        let protected = if PROTECTED.iter().any(|name| runs(name)) { Reach::Shortcut } else { Reach::Full };
        strictest(&self.games, runs).unwrap_or(Reach::Full).max(protected)
    }

    /// Faut-il connaître les programmes en arrière-plan ? Sinon, inutile de les surveiller.
    pub fn need_running(&self) -> bool {
        self.windows_key || !self.games.is_empty()
    }
}

fn strictest(rules: &[Rule], applies: impl Fn(&str) -> bool) -> Option<Reach> {
    rules.iter().filter(|(name, _)| applies(name)).map(|(_, reach)| *reach).max()
}

/// Windows ne distingue pas la casse des noms de fichiers.
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const E: u16 = 0x45;
    const CTRL: u16 = 0xA2;
    const SHIFT: u16 = 0xA0;

    fn play(events: &[(u16, bool)]) -> Vec<u16> {
        let mut keys = WinKey::default();
        let alone = |(key, down): &(u16, bool)| match keys.on_key(*key, *down, false) {
            Verdict::Alone(key) => Some(key),
            Verdict::Pass => None,
        };
        events.iter().filter_map(alone).collect()
    }

    #[test]
    fn the_windows_key_alone_is_seen_on_release_even_after_auto_repeat() {
        assert_eq!(play(&[(LEFT_WIN, true), (LEFT_WIN, false)]), [LEFT_WIN]);
        assert_eq!(play(&[(RIGHT_WIN, true), (RIGHT_WIN, true), (RIGHT_WIN, true), (RIGHT_WIN, false)]), [RIGHT_WIN]);
        let twice = [(LEFT_WIN, true), (E, true), (E, false), (LEFT_WIN, false), (LEFT_WIN, true), (LEFT_WIN, false)];
        assert_eq!(play(&twice), [LEFT_WIN], "chaque appui est jugé seul");
    }

    #[test]
    fn combinations_stay_with_windows() {
        let cases: &[&[(u16, bool)]] = &[
            &[(LEFT_WIN, true), (E, true), (E, false), (LEFT_WIN, false)],
            &[(LEFT_WIN, true), (E, true), (LEFT_WIN, false), (E, false)], // Windows relâchée en premier
            &[(LEFT_WIN, true), (SHIFT, true), (0x53, true), (0x53, false), (SHIFT, false), (LEFT_WIN, false)],
            &[(CTRL, true), (LEFT_WIN, true), (LEFT_WIN, false), (CTRL, false)], // Ctrl déjà tenue
            &[(E, true), (LEFT_WIN, true), (LEFT_WIN, false), (E, false)],       // frappe en cours
            &[(LEFT_WIN, true), (RIGHT_WIN, true), (RIGHT_WIN, false), (LEFT_WIN, false)],
        ];
        for case in cases {
            assert!(play(case).is_empty(), "{case:?}");
        }
    }

    #[test]
    fn our_own_events_and_stray_releases_are_ignored() {
        let mut keys = WinKey::default();
        for (down, ours) in [(true, true), (false, true), (false, false)] {
            assert_eq!(keys.on_key(LEFT_WIN, down, ours), Verdict::Pass);
        }
    }

    #[test]
    fn whatever_is_held_when_the_hook_comes_back_the_key_works_again() {
        for held in 1..255u16 {
            let mut keys = WinKey::resume(|key| key == held);
            if !matches!(held, 1..=6 | 0x10..=0x12) {
                assert!(!keys.idle(), "{held:#x}");
                keys.on_key(LEFT_WIN, true, false);
                assert_eq!(keys.on_key(LEFT_WIN, false, false), Verdict::Pass, "{held:#x} encore tenue");
                keys.on_key(held, false, false);
            }
            assert!(keys.idle(), "{held:#x} reste notée enfoncée");
            keys.on_key(LEFT_WIN, true, false);
            assert_eq!(keys.on_key(LEFT_WIN, false, false), Verdict::Alone(LEFT_WIN), "{held:#x}");
        }
    }

    fn rules(windows_key: bool, apps: &[(&str, Reach)], games: &[(&str, Reach)]) -> Rules {
        let owned = |list: &[(&str, Reach)]| list.iter().map(|(name, reach)| ((*name).into(), *reach)).collect();
        Rules { windows_key, apps: owned(apps), games: owned(games) }
    }

    fn decide(rules: &Rules, active: &str, fullscreen: bool, running: &[&str]) -> Reach {
        let running: Vec<String> = running.iter().map(|name| (*name).into()).collect();
        rules.decide(&Context { active: Some(active), fullscreen, running: Some(&running) })
    }

    #[test]
    fn by_default_the_shortcut_is_always_there_and_the_hook_never() {
        let default = Rules::default();
        assert!(!default.need_running(), "rien à surveiller");
        assert_eq!(decide(&default, "firefox.exe", false, &[]), Reach::Shortcut);
        assert_eq!(decide(&default, "jeu-inconnu.exe", true, &["LeagueClient.exe"]), Reach::Shortcut);
        assert_eq!(default.decide(&Context { active: None, fullscreen: false, running: None }), Reach::Shortcut);
        assert_eq!(decide(&default, "league of legends.EXE", true, &[]), Reach::Off, "la partie reçoit tout");
    }

    #[test]
    fn the_hook_goes_as_soon_as_riot_runs_and_in_any_unknown_full_screen() {
        let on = rules(true, &[], &[]);
        assert_eq!(decide(&on, "firefox.exe", false, &["explorer.exe"]), Reach::Full);
        for name in PROTECTED {
            assert_eq!(decide(&on, "firefox.exe", false, &["explorer.exe", &name.to_uppercase()]), Reach::Shortcut);
        }
        assert_eq!(decide(&on, "jeu-inconnu.exe", true, &[]), Reach::Shortcut);
        assert_eq!(decide(&on, "VALORANT-Win64-Shipping.exe", false, &["VALORANT-Win64-Shipping.exe"]), Reach::Off);
    }

    #[test]
    fn not_knowing_means_no_hook() {
        let (on, none): (_, &[String]) = (rules(true, &[], &[]), &[]);
        for (active, running) in [(None, Some(none)), (Some("firefox.exe"), None), (None, None)] {
            assert_eq!(on.decide(&Context { active, fullscreen: false, running }), Reach::Shortcut);
        }
    }

    #[test]
    fn a_rule_for_an_application_passes_before_the_full_screen_but_never_before_riot() {
        let mine = rules(true, &[("vlc.exe", Reach::Full), ("mstsc.exe", Reach::Off)], &[]);
        assert_eq!(decide(&mine, "VLC.exe", true, &[]), Reach::Full);
        assert_eq!(decide(&mine, "mstsc.exe", false, &[]), Reach::Off);
        assert_eq!(decide(&mine, "vlc.exe", true, &["LeagueClient.exe"]), Reach::Shortcut);
        let loose = rules(true, &[("League of Legends.exe", Reach::Full)], &[("LeagueClient.exe", Reach::Full)]);
        let running = ["LeagueClient.exe", "League of Legends.exe"];
        assert_eq!(decide(&loose, "League of Legends.exe", true, &running), Reach::Shortcut, "jamais de crochet");
    }

    #[test]
    fn a_game_of_the_user_counts_in_the_background_even_without_the_hook() {
        let mine = rules(false, &[], &[("Jeu été.exe", Reach::Off)]);
        assert!(mine.need_running());
        assert_eq!(decide(&mine, "firefox.exe", false, &["JEU ÉTÉ.exe"]), Reach::Off);
        assert_eq!(decide(&mine, "firefox.exe", false, &[]), Reach::Shortcut);
        let twice = rules(true, &[], &[("a.exe", Reach::Off), ("A.exe", Reach::Full)]);
        assert_eq!(decide(&twice, "firefox.exe", false, &["a.exe"]), Reach::Off, "la plus discrète l'emporte");
    }
}
