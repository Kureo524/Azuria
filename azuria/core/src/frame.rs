//! Le cadre : où vont ses quatre bandes sur chaque écran, leurs pixels, quand il s'efface, et ce qui change quand les
//! écrans changent.
//!
//! Des bandes plutôt qu'une fenêtre de la taille de l'écran : rien ne couvre les applications ni un jeu, et la mémoire
//! suit la surface dessinée. Les bandes du haut et du bas portent les coins ; elles se touchent toutes au pixel près.

use crate::tokens::{Rgb, Tokens};

/// Étendue d'une courbe pour un rayon de 1, et part de cette étendue couverte par chaque poignée. Les mêmes valeurs que
/// `ui/qml/FrameShape.qml` (`ext`, `bend`) : un panneau dessiné par Qt doit prolonger ce cadre sans couture. Un test
/// compare les deux fichiers.
const EXTENT: f64 = 1.28;
const BEND: f64 = 0.75;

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
    pub color: Rgb,
}

impl Look {
    pub fn from_tokens(tokens: &Tokens) -> Option<Look> {
        let number = |path| tokens.get(path)?.as_f64();
        Some(Look {
            thickness: number("frame.thickness")?,
            corner: number("radius.window")? * EXTENT,
            color: Rgb::parse(tokens.get("role.frame")?.as_str()?)?,
        })
    }

    /// Épaisseur en pixels : entière, au moins un pixel, pour que le bord intérieur soit net.
    fn thick(&self, scale: f64) -> i32 {
        ((self.thickness * scale).round() as i32).max(1)
    }
}

/// Une bande : sa place, et ses pixels ligne par ligne (0xAARRGGBB, couleur prémultipliée par l'opacité).
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub place: Rect,
    pub pixels: Vec<u32>,
}

/// Les quatre bandes d'un écran, dans l'ordre haut, bas, gauche, droite. `None` si l'écran est trop petit pour un cadre.
pub fn bands(screen: &Screen, look: Look) -> Option<[Rect; 4]> {
    let b = screen.bounds;
    let thick = look.thick(screen.scale);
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

/// Les quatre bandes d'un écran avec leurs pixels, dans l'ordre de [`bands`].
pub fn paint(screen: &Screen, look: Look) -> Option<[Band; 4]> {
    let places = bands(screen, look)?;
    let thick = look.thick(screen.scale) as usize;
    let corner = corner(look.corner * screen.scale);
    let (width, tall) = (places[0].width() as usize, places[0].height() as usize);
    let solid = tint(look.color, 1.0);
    let mut top = vec![0; width * tall];
    for (y, row) in top.chunks_exact_mut(width).enumerate() {
        if y < thick {
            row.fill(solid);
            continue;
        }
        row[..thick].fill(solid);
        row[width - thick..].fill(solid);
        for (x, part) in corner[y - thick].iter().enumerate() {
            let color = tint(look.color, *part);
            row[thick + x] = color;
            row[width - 1 - thick - x] = color;
        }
    }
    let bottom = top.chunks_exact(width).rev().flatten().copied().collect();
    let side = vec![solid; (places[2].width() * places[2].height()) as usize];
    let pixels = [top, bottom, side.clone(), side];
    let mut painted = places.into_iter().zip(pixels).map(|(place, pixels)| Band { place, pixels });
    Some(std::array::from_fn(|_| painted.next().expect("quatre bandes")))
}

/// Part de chaque pixel couverte par le cadre dans un coin intérieur, de 0 à 1 : lignes, puis colonnes, depuis l'angle.
fn corner(extent: f64) -> Vec<Vec<f64>> {
    const SLICES: usize = 16;
    let size = extent.ceil().max(0.0) as usize;
    let mut rows = vec![vec![0.0; size]; size];
    for (y, row) in rows.iter_mut().enumerate() {
        for slice in 0..SLICES {
            let edge = curve(y as f64 + (slice as f64 + 0.5) / SLICES as f64, extent);
            for (x, part) in row.iter_mut().enumerate() {
                *part += (edge - x as f64).clamp(0.0, 1.0) / SLICES as f64;
            }
        }
    }
    rows
}

/// Distance entre le bord vertical et la courbe, à la hauteur `y` sous le bord horizontal. La courbe est la cubique de
/// `FrameShape.qml`, de (extent, 0) à (0, extent), symétrique : la même formule donne les deux coordonnées.
fn curve(y: f64, extent: f64) -> f64 {
    if y >= extent {
        return 0.0;
    }
    let along = |t: f64| extent * (3.0 * (1.0 - t) * t * t * (1.0 - BEND) + t * t * t);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if along(middle) < y { low = middle } else { high = middle }
    }
    along(1.0 - low)
}

fn tint(Rgb(r, g, b): Rgb, opacity: f64) -> u32 {
    let alpha = (opacity * 255.0).round();
    let part = |c: u8| (f64::from(c) * alpha / 255.0).round() as u32;
    (alpha as u32) << 24 | part(r) << 16 | part(g) << 8 | part(b)
}

/// Une fenêtre visible d'une application, telle que Windows la décrit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub bounds: Rect,
    pub maximized: bool,
}

/// Le cadre de cet écran s'efface-t-il ? Oui dès qu'une fenêtre y est maximisée ou le couvre en entier (jeu, vidéo). Une
/// fenêtre maximisée laisse la place de la barre des tâches et dépasse ses propres bords : seul son centre compte.
pub fn covered(screen: &Screen, windows: &[Window]) -> bool {
    let s = screen.bounds;
    windows.iter().any(|w| {
        let b = w.bounds;
        if w.maximized {
            let (x, y) = (b.left + b.width() / 2, b.top + b.height() / 2);
            (s.left..s.right).contains(&x) && (s.top..s.bottom).contains(&y)
        } else {
            b.left <= s.left && b.top <= s.top && b.right >= s.right && b.bottom >= s.bottom
        }
    })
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

    const COLOR: Rgb = Rgb(0x20, 0x26, 0x2E);
    const LOOK: Look = Look { thickness: 6.0, corner: 16.0 * EXTENT, color: COLOR };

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
        let thin = Look { thickness: 0.2, corner: 0.0, color: COLOR };
        assert_eq!(bands(&screen("a", 0, 0, 800, 600, 1.0), thin).unwrap()[2].width(), 1);
        assert_eq!(bands(&screen("a", 0, 0, 800, 40, 1.0), LOOK), None);
    }

    #[test]
    fn the_look_comes_from_the_shipped_tokens_and_matches_the_qt_shape() {
        let tokens = Tokens::parse(include_str!("../../ui/tokens.json")).unwrap();
        assert_eq!(Look::from_tokens(&tokens), Some(LOOK));
        let shape = include_str!("../../ui/qml/FrameShape.qml");
        for (name, value) in [("ext", EXTENT), ("bend", BEND)] {
            assert!(shape.contains(&format!("readonly property real {name}: {value}")), "{name}");
        }
    }

    #[test]
    fn the_pixels_are_solid_on_the_edges_smooth_in_the_corners_and_empty_inside() {
        for scale in [1.0, 1.25, 1.5, 3.0] {
            let screen = screen("a", 0, 0, 1920, 1080, scale);
            let [top, bottom, left, right] = paint(&screen, LOOK).unwrap();
            for band in [&top, &bottom, &left, &right] {
                assert_eq!(band.pixels.len(), (band.place.width() * band.place.height()) as usize);
            }
            assert!(left.pixels.iter().chain(&right.pixels).all(|p| *p == 0xFF20_262E));
            let (w, thick) = (1920, LOOK.thick(scale) as usize);
            let at = |x: usize, y: usize| top.pixels[y * w + x];
            assert!((0..thick).all(|y| (0..w).all(|x| at(x, y) == 0xFF20_262E)));
            assert_eq!(at(w / 2, thick), 0, "rien sous le bord droit");
            assert_eq!(at(thick, thick), 0xFF20_262E, "l'angle est plein");
            for y in 0..top.place.height() as usize {
                let row: Vec<u32> = (0..w).map(|x| at(x, y)).collect();
                assert!(row.iter().eq(row.iter().rev()), "symétrie gauche-droite, ligne {y}");
                let alpha: Vec<u32> = row[..w / 2].iter().map(|p| p >> 24).collect();
                assert!(alpha.is_sorted_by(|a, b| a >= b), "de plus en plus vide vers l'intérieur, ligne {y}");
                assert!(row.iter().all(|p| (p & 0xFF) <= p >> 24), "couleur prémultipliée");
            }
            assert!(bottom.pixels.chunks_exact(w).rev().flatten().eq(&top.pixels), "bas = haut retourné");
        }
    }

    #[test]
    fn the_corner_follows_the_curve_of_the_qt_shape() {
        // Points de contrôle de `FrameShape.qml` : (1, 0) (0,25, 0) (0, 0,25) (0, 1), à l'étendue près.
        for extent in [20.48, 61.44] {
            for t in [0.0f64, 0.25, 0.5, 0.75, 0.9] {
                let along = |a: f64, b: f64, c: f64, d: f64| {
                    let u = 1.0 - t;
                    extent * (u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d)
                };
                let (x, y) = (along(1.0, 0.25, 0.0, 0.0), along(0.0, 0.0, 0.25, 1.0));
                assert!((curve(y, extent) - x).abs() < 1e-6, "t = {t}");
            }
            assert_eq!(curve(extent, extent), 0.0);
        }
    }

    #[test]
    fn the_frame_leaves_only_the_screen_that_is_filled() {
        let (a, b) = (screen("a", -1920, 0, 1920, 1080, 1.0), screen("b", 0, 0, 2560, 1600, 1.5));
        let at = |left, top, right, bottom, maximized| Window { bounds: Rect { left, top, right, bottom }, maximized };
        let hidden = |w: Window| (covered(&a, &[w]), covered(&b, &[w]));
        assert_eq!(hidden(at(-1928, -8, 8, 1040, true)), (true, false), "maximisée, barre des tâches visible");
        assert_eq!(hidden(at(0, 0, 2560, 1600, false)), (false, true), "jeu en plein écran");
        assert_eq!(hidden(at(-1920, 0, 2560, 1600, false)), (true, true), "étalée sur les deux");
        assert_eq!(hidden(at(8, 8, 2552, 1592, false)), (false, false), "grande fenêtre normale");
        assert_eq!(hidden(at(0, 0, 2560, 1599, false)), (false, false), "il manque une ligne");
        assert!(!covered(&a, &[]));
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
