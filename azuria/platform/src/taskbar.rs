//! Les barres des tâches de Windows : les cacher, les montrer, et leur masquage automatique.
//!
//! Rien n'est chargé dans l'Explorateur : une barre est une fenêtre qu'on cache, et le masquage automatique est un réglage
//! documenté (`ABM_SETSTATE`), qui laisse leur place aux fenêtres maximisées.

use crate::{process, screens, windows as others};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, IsWindowVisible, SMTO_ABORTIFHUNG, SW_HIDE, SW_SHOWNA,
    SendMessageTimeoutW, ShowWindow, WM_NULL,
};
use windows::core::HSTRING;

/// L'Explorateur enregistre ses réglages quelques secondes après son démarrage (5 à 7 s, relevé le 25 décembre 2026), puis
/// plus en cours de session.
const SETTLED: Duration = Duration::from_secs(12);

/// Le nom de la barre principale. Les autres portent celui de leur écran.
pub const MAIN: &str = "principale";

/// Les barres, reconnues à leur classe, celle de la principale d'abord. Les tests en créent d'autres : jamais ils ne touchent aux vraies.
#[derive(Clone, Copy, Debug)]
pub struct Bars(&'static [&'static str]);

/// Celles de Windows, la principale d'abord.
pub const WINDOWS: Bars = Bars(others::TASKBARS);

impl Bars {
    #[cfg(test)]
    pub(crate) const fn test(classes: &'static [&'static str]) -> Bars {
        Bars(classes)
    }

    fn windows(self) -> Vec<HWND> {
        let mut found = Vec::new();
        for class in self.0 {
            let (class, mut after) = (HSTRING::from(*class), None);
            // SAFETY: nom vivant pendant l'appel ; une fenêtre disparue entre-temps arrête la recherche.
            while let Ok(bar) = unsafe { FindWindowExW(None, after, &class, None) } {
                found.push(bar);
                after = Some(bar);
            }
        }
        found
    }

    /// Le programme des barres, l'Explorateur. `None` s'il n'est pas là.
    pub fn process(self) -> Option<u32> {
        let mut id = 0;
        // SAFETY: un entier à nous ; une fenêtre disparue laisse 0.
        unsafe { GetWindowThreadProcessId(*self.windows().first()?, Some(&mut id)) };
        Some(id).filter(|id| *id != 0)
    }

    /// Temps à attendre avant de toucher au masquage automatique, pour que l'Explorateur ne l'enregistre pas. Zéro : c'est
    /// bon. `None` : son âge est inconnu, ne pas y toucher.
    pub fn unsettled(self) -> Option<Duration> {
        process::age(self.process()?).ok().map(|age| SETTLED.saturating_sub(age))
    }

    /// Le masquage automatique est-il actif ? Le même pour toutes les barres. `None` : l'Explorateur est absent ou bloqué, et
    /// la question attendrait sa réponse sans limite.
    pub fn auto_hide(self) -> Option<bool> {
        self.windows().first().copied().filter(|bar| responds(*bar))?;
        let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        // SAFETY: structure à nous, de la taille annoncée.
        Some(unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 & ABS_AUTOHIDE != 0 })
    }

    /// Le nom d'une barre : [`MAIN`], ou son écran. L'Explorateur garde un temps la barre d'un écran débranché, cachée et hors
    /// de tout écran, ou repliée sur le principal : elle n'est à personne.
    fn name(self, bar: HWND) -> Option<String> {
        if others::class(bar) == self.0[0] {
            return Some(MAIN.into());
        }
        screens::under(bar).filter(|screen| !screen.primary).map(|screen| screen.id)
    }

    /// Chaque barre par son nom, et si elle est montrée. La principale d'abord.
    pub fn list(self) -> Vec<(String, bool)> {
        // SAFETY: lecture d'état.
        let visible = |bar| unsafe { IsWindowVisible(bar) }.as_bool();
        self.windows().into_iter().filter_map(|bar| Some((self.name(bar)?, visible(bar)))).collect()
    }

    /// Montre ou cache une barre, par son nom. Un Explorateur bloqué est laissé tranquille : à retenter.
    ///
    /// Ordre direct, pas `ShowWindowAsync` : l'Explorateur perd parfois un ordre déposé, ou l'exécute après le suivant
    /// (1 sur 12 au repos, relevé le 25 décembre 2026 ; aucun en direct).
    pub fn show(self, name: &str, visible: bool) {
        for bar in self.windows() {
            // SAFETY: lecture d'état.
            let now = unsafe { IsWindowVisible(bar) }.as_bool();
            if now != visible && self.name(bar).is_some_and(|n| n == name) && responds(bar) {
                // SAFETY: la fenêtre peut avoir disparu : l'appel échoue sans effet. Sans prendre le clavier.
                let _ = unsafe { ShowWindow(bar, if visible { SW_SHOWNA } else { SW_HIDE }) };
            }
        }
    }

    pub(crate) fn contains(self, window: HWND) -> bool {
        self.0.contains(&others::class(window).as_str())
    }
}

/// Active ou non le masquage automatique. L'Explorateur déplace lui-même les fenêtres maximisées. Rien s'il ne répond pas.
pub fn set_auto_hide(on: bool) {
    let Some(bar) = WINDOWS.windows().first().copied().filter(|bar| responds(*bar)) else { return };
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: bar,
        lParam: LPARAM(if on { ABS_AUTOHIDE as isize } else { 0 }),
        ..Default::default()
    };
    // SAFETY: structure à nous, de la taille annoncée.
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut data) };
}

/// Son programme traite-t-il ses messages ?
fn responds(window: HWND) -> bool {
    // SAFETY: message sans effet ni pointeur, avec une limite de temps.
    unsafe { SendMessageTimeoutW(window, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None) }.0 != 0
}

#[cfg(test)]
mod tests {
    use super::{Bars, MAIN, WINDOWS};
    use crate::testing::{Other, shell_class, window};
    use std::time::Duration;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, IsWindowVisible};
    use windows::core::w;

    /// Une barre à nous, hors de tout écran.
    const OURS: Bars = Bars(&["Azuria.Test.Bar"]);

    #[test]
    fn a_frozen_explorer_is_left_alone_and_never_blocks_us() {
        const FROZEN: Bars = Bars(&["Azuria.Test.Frozen"]);
        let mut other = Other::launch(&std::env::current_exe().unwrap());
        assert_eq!(FROZEN.auto_hide(), None, "pas de barre");
        other.ask("frozen bar"); // sa fenêtre ne lit pas ses messages entre deux ordres
        let list = FROZEN.list();
        assert_eq!(list, [(MAIN.into(), true)]);
        let begun = std::time::Instant::now();
        assert_eq!(FROZEN.auto_hide(), None);
        FROZEN.show(MAIN, false);
        assert!(begun.elapsed() < Duration::from_secs(3), "{:?}", begun.elapsed());
        assert_eq!(FROZEN.list(), list, "à retenter");
    }

    #[test]
    fn a_bar_is_found_on_its_screen_hidden_and_shown() {
        assert_eq!(OURS.unsettled(), None, "sans barre, on ne sait pas");
        let bar = window(shell_class(w!("Azuria.Test.Bar")));
        // SAFETY: fenêtre de ce fil.
        let visible = || unsafe { IsWindowVisible(bar) }.as_bool();
        assert_eq!(OURS.list(), [(MAIN.into(), true)]);
        assert_eq!(OURS.process(), Some(std::process::id()));
        let left = OURS.unsettled().unwrap();
        assert!(left <= super::SETTLED, "{left:?}");
        assert!(super::SETTLED >= Duration::from_secs(10), "l'Explorateur enregistre jusqu'à 7 s après son démarrage");

        OURS.show("un autre écran", false);
        assert!(visible());
        OURS.show(MAIN, false);
        assert!(!visible());
        assert_eq!(OURS.list(), [(MAIN.into(), false)]);
        OURS.show(MAIN, true);
        assert!(visible());
        // La même, secondaire : hors de tout écran, elle n'est à personne.
        assert_eq!(Bars(&["Azuria.Test.NoBar", "Azuria.Test.Bar"]).list(), []);

        // SAFETY: fenêtre de ce fil, détruite une seule fois.
        unsafe { DestroyWindow(bar) }.unwrap();
        assert_eq!(OURS.list(), []);
        assert_eq!(OURS.process(), None);
    }

    /// Lecture seule : les vraies barres.
    #[test]
    fn windows_has_at_most_one_bar_per_screen() {
        let bars = WINDOWS.list();
        for (i, (screen, _)) in bars.iter().enumerate() {
            assert!(bars[..i].iter().all(|(other, _)| other != screen), "{bars:?}");
        }
    }
}
