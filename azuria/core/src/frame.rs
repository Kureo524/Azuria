//! Où va le cadre : quatre bandes par écran, en pixels, et ce qui change quand les écrans changent.
//!
//! Des bandes plutôt qu'une fenêtre de la taille de l'écran : rien ne couvre les applications ni un jeu, et la mémoire
//! suit la surface dessinée. Les bandes du haut et du bas portent les coins ; elles se touchent toutes au pixel près.

/// Un rectangle en pixels du bureau ; `right` et `bottom` sont exclus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Un écran tel que Windows le décrit.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Nom donné par Windows, unique parmi les écrans présents.
    pub id: String,
    pub bounds: Rect,
    /// 1,0 pour 100 %, 1,25 pour 125 %…
    pub scale: f64,
    pub primary: bool,
}

/// L'allure du cadre, en unités indépendantes de l'échelle (`ui/tokens.json`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub thickness: f64,
    /// Étendue d'un coin intérieur, à partir du bord intérieur du cadre.
    pub corner: f64,
}

/// Les quatre bandes d'un écran, dans l'ordre haut, bas, gauche, droite. `None` si l'écran est trop petit pour un cadre.
pub fn bands(screen: &Screen, look: Look) -> Option<[Rect; 4]> {
    let b = screen.bounds;
    // Épaisseur entière, au moins un pixel : le bord intérieur tombe sur un pixel, sans flou.
    let thick = ((look.thickness * screen.scale).round() as i32).max(1);
    let tall = thick + (look.corner * screen.scale).ceil().max(0.0) as i32;
    if b.width() < 2 * tall || b.height() < 2 * tall {
        return None;
    }
    let (upper, lower) = (b.top + tall, b.bottom - tall);
    Some([
        Rect { bottom: upper, ..b },
        Rect { top: lower, ..b },
        Rect { top: upper, bottom: lower, right: b.left + thick, ..b },
        Rect { top: upper, bottom: lower, left: b.right - thick, ..b },
    ])
}

/// Ce qu'il faut faire quand la liste des écrans change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// Écrans sans cadre, à équiper.
    pub added: Vec<Screen>,
    /// Même écran, autre place, taille ou échelle : cadre à refaire.
    pub moved: Vec<Screen>,
    /// Écrans partis : cadre à détruire.
    pub removed: Vec<String>,
}

/// Compare deux listes d'écrans. Un écran qui ne fait que devenir principal ne change pas de cadre.
pub fn changes(before: &[Screen], after: &[Screen]) -> Changes {
    let mut found = Changes::default();
    for screen in after {
        match before.iter().find(|old| old.id == screen.id) {
            None => found.added.push(screen.clone()),
            Some(old) if (old.bounds, old.scale) != (screen.bounds, screen.scale) => found.moved.push(screen.clone()),
            Some(_) => {}
        }
    }
    let gone = before.iter().filter(|old| after.iter().all(|screen| screen.id != old.id));
    found.removed = gone.map(|old| old.id.clone()).collect();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Look = Look { thickness: 6.0, corner: 16.0 * 1.28 };

    fn screen(id: &str, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Screen {
        let bounds = Rect { left, top, right: left + width, bottom: top + height };
        Screen { id: id.into(), bounds, scale, primary: false }
    }

    #[test]
    fn the_bands_follow_the_edges_without_overlap_or_gap() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let screen = screen("a", -3840, -1080, 3840, 2160, scale);
            let b = screen.bounds;
            let [top, bottom, left, right] = bands(&screen, LOOK).unwrap();
            assert_eq!((top.left, top.top, top.right), (b.left, b.top, b.right));
            assert_eq!((bottom.left, bottom.bottom, bottom.right), (b.left, b.bottom, b.right));
            assert_eq!((left.left, left.top, left.bottom), (b.left, top.bottom, bottom.top));
            assert_eq!((right.right, right.top, right.bottom), (b.right, top.bottom, bottom.top));
            let thick = (6.0 * scale).round() as i32;
            assert_eq!((left.width(), right.width(), top.height()), (thick, thick, bottom.height()), "{scale}");
            assert!(f64::from(top.height() - thick) >= LOOK.corner * scale, "le coin tient dans la bande");
        }
    }

    #[test]
    fn the_frame_stays_visible_at_any_scale_and_skips_a_tiny_screen() {
        let thin = Look { thickness: 0.2, corner: 0.0 };
        assert_eq!(bands(&screen("a", 0, 0, 800, 600, 1.0), thin).unwrap()[2].width(), 1);
        assert_eq!(bands(&screen("a", 0, 0, 800, 40, 1.0), LOOK), None);
    }

    #[test]
    fn only_what_changed_is_rebuilt() {
        let (a, b) = (screen("a", 0, 0, 1920, 1080, 1.0), screen("b", 1920, 0, 2560, 1440, 1.25));
        let mut main = a.clone();
        main.primary = true;
        assert_eq!(changes(&[a.clone(), b.clone()], &[b.clone(), main]), Changes::default());

        let scaled = Screen { scale: 1.5, ..b.clone() };
        let c = screen("c", 0, 1080, 1280, 720, 1.0);
        let found = changes(&[a, b], &[scaled.clone(), c.clone()]);
        assert_eq!(found, Changes { added: vec![c], moved: vec![scaled], removed: vec!["a".into()] });
    }
}
