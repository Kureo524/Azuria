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
///
/// Rien n'est retenu des autres touches. Le crochet ne voit pas ce qui est tapé dans une fenêtre d'administrateur : à compter
/// lui-même, il croirait enfoncée une touche relâchée là-bas. Seules celles qui font une combinaison sont demandées à Windows,
/// au moment de l'appui : il lui arrive de garder une autre touche « enfoncée » (Échap, relevé en CI le 26 décembre 2026).
#[derive(Debug, Default)]
pub struct WinKey {
    held: Option<u16>,
    alone: bool,
}

impl WinKey {
    /// `ours` : événement envoyé par Azuria. Ceux des autres programmes (bureau à distance, clavier à l'écran) comptent comme
    /// ceux de l'utilisateur. `pressed` : l'état des touches juste avant cet événement.
    pub fn on_key(&mut self, key: u16, down: bool, ours: bool, pressed: impl Fn(u16) -> bool) -> Verdict {
        if ours {
            return Verdict::Pass;
        }
        match (key == LEFT_WIN || key == RIGHT_WIN, down) {
            (true, true) if pressed(key) => {} // répétition automatique, ou appui d'avant le crochet
            (true, true) => {
                self.held = Some(key);
                self.alone = !COMBINING.iter().any(|other| *other != key && pressed(*other));
            }
            (true, false) if self.held == Some(key) => {
                self.held = None;
                if self.alone {
                    return Verdict::Alone(key);
                }
            }
            (true, false) => {}
            (false, down) => self.alone &= !down,
        }
        Verdict::Pass
    }
}

/// Maj, Ctrl et Alt, à gauche et à droite, et les deux touches Windows.
const COMBINING: [u16; 8] = [0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, LEFT_WIN, RIGHT_WIN];

/// La touche Windows est-elle au repos ? Le crochet peut alors être remplacé sans manquer son relâchement.
pub fn resting(pressed: impl Fn(u16) -> bool) -> bool {
    !pressed(LEFT_WIN) && !pressed(RIGHT_WIN)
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
    /// Numéro et nom de chaque programme.
    pub running: Option<&'a [(u32, String)]>,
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
        let runs = |name: &str| running.iter().any(|(_, program)| same(program, name));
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

    /// Un clavier : Windows en connaît l'état, même quand le crochet ne voit rien passer.
    #[derive(Default)]
    struct Board {
        keys: WinKey,
        down: Vec<u16>,
    }

    impl Board {
        fn play(&mut self, events: &[(u16, bool)]) -> Vec<u16> {
            let mut alone = Vec::new();
            for (key, down) in events {
                if let Verdict::Alone(key) = self.keys.on_key(*key, *down, false, |other| self.down.contains(&other)) {
                    alone.push(key);
                }
                self.unseen(*key, *down);
            }
            alone
        }

        /// Tapée dans une fenêtre d'administrateur, ou avant la pose du crochet.
        fn unseen(&mut self, key: u16, down: bool) {
            self.down.retain(|other| *other != key);
            if down {
                self.down.push(key);
            }
        }
    }

    fn play(events: &[(u16, bool)]) -> Vec<u16> {
        Board::default().play(events)
    }

    const TAP: [(u16, bool); 2] = [(LEFT_WIN, true), (LEFT_WIN, false)];

    #[test]
    fn the_windows_key_alone_is_seen_on_release_even_after_auto_repeat() {
        assert_eq!(play(&TAP), [LEFT_WIN]);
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
            &[(LEFT_WIN, true), (RIGHT_WIN, true), (RIGHT_WIN, false), (LEFT_WIN, false)],
            &[(LEFT_WIN, true), (RIGHT_WIN, true), (LEFT_WIN, false), (RIGHT_WIN, false)],
        ];
        for case in cases {
            assert!(play(case).is_empty(), "{case:?}");
        }
    }

    #[test]
    fn our_own_events_and_stray_releases_are_ignored() {
        let mut keys = WinKey::default();
        for (down, ours) in [(true, true), (false, true), (false, false)] {
            assert_eq!(keys.on_key(LEFT_WIN, down, ours, |_| false), Verdict::Pass);
        }
    }

    #[test]
    fn what_the_hook_did_not_see_never_leaves_the_key_dead() {
        // Ctrl+Maj+Échap : le Gestionnaire des tâches passe devant, en administrateur, et avale les relâchements.
        let mut board = Board::default();
        board.play(&[(CTRL, true), (SHIFT, true), (0x1B, true)]);
        [0x1B, SHIFT, CTRL].into_iter().for_each(|key| board.unseen(key, false));
        assert_eq!(board.play(&TAP), [LEFT_WIN]);

        // Win+X, dont la fin est avalée de même.
        board.play(&[(LEFT_WIN, true), (0x58, true)]);
        [0x58, LEFT_WIN].into_iter().for_each(|key| board.unseen(key, false));
        assert_eq!(board.play(&TAP), [LEFT_WIN]);

        // Le crochet est posé pendant que Windows, puis Ctrl, est tenue.
        let mut board = Board::default();
        board.unseen(LEFT_WIN, true);
        assert!(board.play(&TAP).is_empty(), "son appui n'a pas été vu");
        board.unseen(CTRL, true);
        assert!(board.play(&TAP).is_empty(), "Ctrl est tenue");
        assert_eq!(board.play(&[(CTRL, false), TAP[0], TAP[1]]), [LEFT_WIN]);
    }

    #[test]
    fn a_key_still_down_or_stuck_does_not_silence_the_windows_key() {
        let mut board = Board::default();
        board.unseen(0x1B, true); // Windows la croit enfoncée pour de bon
        assert_eq!(board.play(&TAP), [LEFT_WIN]);
        let typing = [(E, true), TAP[0], (E, false), TAP[1]];
        assert_eq!(board.play(&typing), [LEFT_WIN], "la dernière lettre d'un mot tapé vite");
        for key in COMBINING {
            let mut board = Board::default();
            board.unseen(key, true);
            assert!(key == LEFT_WIN || board.play(&TAP).is_empty(), "{key:#x}");
        }
        assert!(resting(|key| key == 0x1B) && !resting(|key| key == RIGHT_WIN));
    }

    fn rules(windows_key: bool, apps: &[(&str, Reach)], games: &[(&str, Reach)]) -> Rules {
        let owned = |list: &[(&str, Reach)]| list.iter().map(|(name, reach)| ((*name).into(), *reach)).collect();
        Rules { windows_key, apps: owned(apps), games: owned(games) }
    }

    fn decide(rules: &Rules, active: &str, fullscreen: bool, running: &[&str]) -> Reach {
        let running: Vec<(u32, String)> = running.iter().map(|name| (1, (*name).into())).collect();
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
        let (on, none): (_, &[(u32, String)]) = (rules(true, &[], &[]), &[]);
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
