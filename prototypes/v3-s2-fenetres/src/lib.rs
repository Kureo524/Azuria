//! Pavage avec tailles minimales : logique pure, sans Windows.
//!
//! Une application peut refuser la taille demandée. Règle : rien ne déborde, rien ne se recouvre, et chaque fenêtre
//! garde au moins sa taille minimale. On change le moins de choses possible, dans cet ordre :
//!   1. **ratio** : la coupe se décale pour donner à chacun son minimum ;
//!   2. **axe** : une ou plusieurs coupes passent de côte à côte à l'une sur l'autre (ou l'inverse) ;
//!   3. **promotion** : la fenêtre la plus exigeante prend toute la hauteur ou la largeur, à côté des autres ;
//!   4. **flottante** : elle sort du pavage, au-dessus, centrée, entièrement dans l'écran ;
//!   5. **trop grande** : plus grande que l'écran lui-même ; on garde visibles sa barre de titre et ses boutons.

use std::collections::HashMap;

pub type Id = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn size(&self) -> Size {
        Size { w: self.right - self.left, h: self.bottom - self.top }
    }
    pub fn contains(&self, o: &Rect) -> bool {
        o.left >= self.left && o.top >= self.top && o.right <= self.right && o.bottom <= self.bottom
    }
    pub fn overlaps(&self, o: &Rect) -> bool {
        self.left < o.right && o.left < self.right && self.top < o.bottom && o.top < self.bottom
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    SideBySide,
    Stacked,
}

impl Axis {
    fn flipped(self) -> Self {
        match self {
            Axis::SideBySide => Axis::Stacked,
            Axis::Stacked => Axis::SideBySide,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Leaf(Id),
    Split { axis: Axis, ratio: f64, a: Box<Node>, b: Box<Node> },
}

/// Ce qu'il a fallu changer pour que tout tienne, du plus léger au plus lourd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    RatioMoved,
    AxisFlipped,
    Promoted(Id),
    Floated(Id),
    Oversized(Id),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solution {
    pub tiled: Vec<(Id, Rect)>,
    /// Au-dessus des fenêtres pavées.
    pub floating: Vec<(Id, Rect)>,
    pub remedies: Vec<Remedy>,
}

pub struct Problem<'a> {
    pub area: Rect,
    pub gap: i32,
    /// Taille en dessous de laquelle une fenêtre devient inutilisable, même si elle l'accepte.
    pub floor: Size,
    /// Minimum appris pour chaque fenêtre, en relisant la taille qu'elle a vraiment prise.
    pub min: &'a HashMap<Id, Size>,
}

impl Node {
    pub fn ids(&self) -> Vec<Id> {
        match self {
            Node::Leaf(id) => vec![*id],
            Node::Split { a, b, .. } => [a.ids(), b.ids()].concat(),
        }
    }

    /// Coupe la case de la dernière fenêtre, selon sa forme (subdivision dynamique de la spec).
    pub fn insert(self, id: Id, size: Size) -> Node {
        match self {
            Node::Leaf(old) => {
                let axis = if size.w >= size.h { Axis::SideBySide } else { Axis::Stacked };
                split(axis, 0.5, Node::Leaf(old), Node::Leaf(id))
            }
            Node::Split { axis, ratio, a, b } => {
                let rest = match axis {
                    Axis::SideBySide => Size { w: (size.w as f64 * (1.0 - ratio)) as i32, h: size.h },
                    Axis::Stacked => Size { w: size.w, h: (size.h as f64 * (1.0 - ratio)) as i32 },
                };
                Node::Split { axis, ratio, a, b: Box::new(b.insert(id, rest)) }
            }
        }
    }

    /// Retire une fenêtre ; sa voisine reprend la place. `None` si l'arbre devient vide.
    pub fn remove(self, id: Id) -> Option<Node> {
        match self {
            Node::Leaf(i) => (i != id).then_some(Node::Leaf(i)),
            Node::Split { axis, ratio, a, b } => match (a.remove(id), b.remove(id)) {
                (Some(a), Some(b)) => Some(split(axis, ratio, a, b)),
                (one, other) => one.or(other),
            },
        }
    }

    fn splits(&self) -> usize {
        match self {
            Node::Leaf(_) => 0,
            Node::Split { a, b, .. } => 1 + a.splits() + b.splits(),
        }
    }

    /// Inverse les coupes dont le bit est levé (ordre préfixe).
    fn flip(&self, mask: u32, next: &mut u32) -> Node {
        match self {
            Node::Leaf(id) => Node::Leaf(*id),
            Node::Split { axis, ratio, a, b } => {
                let bit = *next;
                *next += 1;
                let axis = if mask.checked_shr(bit).unwrap_or(0) & 1 == 1 { axis.flipped() } else { *axis };
                split(axis, *ratio, a.flip(mask, next), b.flip(mask, next))
            }
        }
    }
}

pub fn split(axis: Axis, ratio: f64, a: Node, b: Node) -> Node {
    Node::Split { axis, ratio, a: Box::new(a), b: Box::new(b) }
}

impl Problem<'_> {
    fn min_of(&self, id: Id) -> Size {
        let m = self.min.get(&id).copied().unwrap_or_default();
        Size { w: m.w.max(self.floor.w), h: m.h.max(self.floor.h) }
    }

    /// Plus petite place dans laquelle tout l'arbre tient.
    fn need(&self, node: &Node) -> Size {
        match node {
            Node::Leaf(id) => self.min_of(*id),
            Node::Split { axis, a, b, .. } => {
                let (a, b) = (self.need(a), self.need(b));
                match axis {
                    Axis::SideBySide => Size { w: a.w + self.gap + b.w, h: a.h.max(b.h) },
                    Axis::Stacked => Size { w: a.w.max(b.w), h: a.h + self.gap + b.h },
                }
            }
        }
    }

    fn fits(&self, node: &Node) -> bool {
        let (need, have) = (self.need(node), self.area.size());
        need.w <= have.w && need.h <= have.h
    }

    fn place(&self, node: &Node, r: Rect, out: &mut Solution) {
        match node {
            Node::Leaf(id) => out.tiled.push((*id, r)),
            Node::Split { axis, ratio, a, b } => {
                let (na, nb) = (self.need(a), self.need(b));
                let (from, to, min_a, min_b) = match axis {
                    Axis::SideBySide => (r.left, r.right, na.w, nb.w),
                    Axis::Stacked => (r.top, r.bottom, na.h, nb.h),
                };
                let wanted = ((to - from - self.gap) as f64 * ratio) as i32;
                let first = wanted.clamp(min_a, to - from - self.gap - min_b);
                if first != wanted && !out.remedies.contains(&Remedy::RatioMoved) {
                    out.remedies.push(Remedy::RatioMoved);
                }
                let mid = from + first;
                let (ra, rb) = match axis {
                    Axis::SideBySide => (Rect { right: mid, ..r }, Rect { left: mid + self.gap, ..r }),
                    Axis::Stacked => (Rect { bottom: mid, ..r }, Rect { top: mid + self.gap, ..r }),
                };
                self.place(a, ra, out);
                self.place(b, rb, out);
            }
        }
    }

    /// Le moins de coupes inversées possible. Au-delà de 10 coupes, une seule inversion à la fois.
    fn with_flips(&self, tree: &Node) -> Option<(Node, bool)> {
        let n = tree.splits() as u32;
        let mut masks: Vec<u32> = if n <= 10 { (0..1 << n).collect() } else { std::iter::once(0).chain((0..n.min(31)).map(|b| 1 << b)).collect() };
        masks.sort_by_key(|m| m.count_ones());
        masks.into_iter().find_map(|m| {
            let t = tree.flip(m, &mut 0);
            self.fits(&t).then_some((t, m != 0))
        })
    }

    pub fn solve(&self, tree: &Node) -> Solution {
        let mut out = Solution::default();
        let mut tree = Some(tree.clone());
        while let Some(current) = tree.take() {
            if let Some((t, flipped)) = self.with_flips(&current) {
                if flipped {
                    out.remedies.push(Remedy::AxisFlipped);
                }
                self.place(&t, self.area, &mut out);
                break;
            }
            // La plus exigeante ; à égalité, la dernière arrivée.
            let worst = current.ids().into_iter().max_by_key(|id| {
                let m = self.min_of(*id);
                (m.w as i64 * m.h as i64, *id)
            });
            let Some(worst) = worst else { break };
            let rest = current.remove(worst);
            if let Some(rest) = &rest
                && let Some(t) = self.promote(rest, worst)
            {
                out.remedies.push(Remedy::Promoted(worst));
                self.place(&t, self.area, &mut out);
                break;
            }
            let rect = self.float(worst, &mut out);
            out.floating.push((worst, rect));
            tree = rest;
        }
        out
    }

    /// Sort `id` du pavage d'office : elle a épuisé les essais, ou refuse tout déplacement.
    pub fn solve_without(&self, tree: &Node, out_of_tree: &[Id]) -> Solution {
        let rest = out_of_tree.iter().fold(Some(tree.clone()), |t, id| t.and_then(|t| t.remove(*id)));
        rest.map(|t| self.solve(&t)).unwrap_or_default()
    }

    fn promote(&self, rest: &Node, id: Id) -> Option<Node> {
        let axes = if self.area.size().w >= self.area.size().h { [Axis::SideBySide, Axis::Stacked] } else { [Axis::Stacked, Axis::SideBySide] };
        axes.into_iter().find_map(|axis| self.with_flips(&split(axis, 0.5, rest.clone(), Node::Leaf(id)))).map(|(t, _)| t)
    }

    /// Centrée, à sa taille minimale, dans l'écran. Trop grande : coin haut droit visible, là où sont les boutons.
    fn float(&self, id: Id, out: &mut Solution) -> Rect {
        let (m, have) = (self.min_of(id), self.area.size());
        let fits = m.w <= have.w && m.h <= have.h;
        out.remedies.push(if fits { Remedy::Floated(id) } else { Remedy::Oversized(id) });
        // Deux flottantes ne se cachent jamais exactement : chacune est décalée de la précédente, sans sortir de l'écran.
        let left = if m.w <= have.w { self.area.left + (have.w - m.w) / 2 } else { self.area.right - m.w };
        let top = if m.h <= have.h { self.area.top + (have.h - m.h) / 2 } else { self.area.top };
        let at = |left: i32, top: i32| Rect { left, top, right: left + m.w, bottom: top + m.h };
        // Première place libre en escalier, en revenant au coin haut gauche quand on touche un bord.
        let step = self.gap.max(8) * 3;
        let (room_x, room_y) = ((have.w - m.w).max(0), (have.h - m.h).max(0));
        let spots = (0..64).map(|n| match (room_x, room_y) {
            (0, 0) => at(left, top + step * n), // aucune marge : on descend, la barre de titre reste visible
            _ => {
                let wrap = |start: i32, min: i32, room: i32| if room == 0 { start } else { min + (start - min + step * n) % (room + 1) };
                let x = if m.w <= have.w { wrap(left, self.area.left, room_x) } else { left };
                at(x, if m.h <= have.h { wrap(top, self.area.top, room_y) } else { top })
            }
        });
        let taken = |r: &Rect| out.floating.iter().any(|(_, o)| (o.left - r.left).abs() < 8 && (o.top - r.top).abs() < 8);
        spots.into_iter().find(|r| !taken(r)).unwrap_or(at(left, top))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { left: 18, top: 18, right: 1902, bottom: 1062 };
    const FLOOR: Size = Size { w: 400, h: 250 };

    fn tree(n: usize) -> Node {
        (1..n).fold(Node::Leaf(0), |t, i| t.insert(i, AREA.size()))
    }
    fn solve(n: usize, min: &[(Id, i32, i32)]) -> Solution {
        let min = min.iter().map(|(i, w, h)| (*i, Size { w: *w, h: *h })).collect();
        let p = Problem { area: AREA, gap: 10, floor: FLOOR, min: &min };
        let s = p.solve(&tree(n));
        check(&p, &s, n);
        s
    }

    /// Les invariants promis au propriétaire.
    fn check(p: &Problem, s: &Solution, n: usize) {
        let mut ids: Vec<Id> = s.tiled.iter().chain(&s.floating).map(|x| x.0).collect();
        ids.sort();
        assert_eq!(ids, (0..n).collect::<Vec<_>>(), "chaque fenêtre est placée une seule fois");
        for (i, (id, r)) in s.tiled.iter().enumerate() {
            assert!(p.area.contains(r), "{id} déborde : {r:?}");
            let m = p.min_of(*id);
            assert!(r.size().w >= m.w && r.size().h >= m.h, "{id} sous son minimum");
            for (_, o) in &s.tiled[i + 1..] {
                let grown = Rect { left: r.left - p.gap, top: r.top - p.gap, right: r.right + p.gap, bottom: r.bottom + p.gap };
                assert!(!grown.overlaps(o), "écart non respecté");
            }
        }
        for (id, r) in &s.floating {
            if s.remedies.contains(&Remedy::Oversized(*id)) || (p.min_of(*id) == p.area.size() && r.left >= p.area.left) {
                assert!(r.top >= p.area.top && r.right <= p.area.right, "barre de titre et boutons visibles");
            } else {
                assert!(p.area.contains(r), "flottante {id} hors de l'écran");
            }
        }
    }

    #[test]
    fn nothing_changes_without_constraints() {
        let s = solve(3, &[]);
        assert!(s.remedies.is_empty() && s.floating.is_empty());
        assert_eq!(s.tiled[0].1.size().w, 937);
    }

    #[test]
    fn ratio_moves_first() {
        assert_eq!(solve(2, &[(1, 1200, 800)]).remedies, [Remedy::RatioMoved]);
    }

    #[test]
    fn then_the_axis_flips() {
        // Deux fenêtres très larges : impossibles côte à côte, possibles l'une sur l'autre.
        assert_eq!(solve(2, &[(0, 1100, 300), (1, 1100, 300)]).remedies, [Remedy::AxisFlipped]);
    }

    #[test]
    fn then_the_window_is_promoted() {
        // Cas mesuré le 18 décembre : 900 × 700 DIP à 125 %, troisième fenêtre, débordait de l'écran.
        let s = solve(3, &[(2, 1125, 875)]);
        assert!(s.remedies.contains(&Remedy::Promoted(2)) && s.floating.is_empty(), "{s:?}");
    }

    #[test]
    fn then_it_floats_inside_the_screen() {
        let s = solve(4, &[(2, 1250, 900), (3, 1300, 900)]);
        assert!(s.remedies.contains(&Remedy::Floated(3)), "{s:?}");
        assert_eq!(s.tiled.len(), 3);
    }

    #[test]
    fn an_oversized_window_keeps_its_buttons_visible() {
        let s = solve(2, &[(1, 2200, 1300)]);
        assert_eq!(s.remedies, [Remedy::Oversized(1)]);
        assert_eq!((s.floating[0].1.top, s.floating[0].1.right), (AREA.top, AREA.right));
    }

    #[test]
    fn several_floating_windows_never_hide_each_other_exactly() {
        let s = solve(4, &[(1, 1500, 1000), (2, 1500, 1000), (3, 1500, 1000)]);
        let mut spots: Vec<_> = s.floating.iter().map(|(_, r)| (r.left, r.top)).collect();
        assert!(spots.len() >= 2);
        spots.sort();
        spots.dedup();
        assert_eq!(spots.len(), s.floating.len());
    }

    #[test]
    fn forty_windows_do_not_panic() {
        let s = solve(40, &[(39, 900, 700)]);
        assert_eq!(s.tiled.len() + s.floating.len(), 40);
    }

    #[test]
    fn removing_a_window_leaves_no_empty_node() {
        for id in 0..5 {
            let t = tree(5).remove(id).unwrap();
            assert_eq!((t.ids().len(), t.splits()), (4, 3));
        }
        assert_eq!(Node::Leaf(0).remove(0), None);
    }

    #[test]
    fn invariants_hold_on_20000_random_desktops() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |n: i32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as i32
        };
        for _ in 0..20_000 {
            let area = Rect { left: -next(4000), top: -next(2000), right: 0, bottom: 0 };
            let area = Rect { right: area.left + 600 + next(3400), bottom: area.top + 500 + next(1900), ..area };
            let n = 1 + next(8) as usize;
            let mut t = Node::Leaf(0);
            for i in 1..n {
                t = t.insert(i, area.size());
            }
            let min: HashMap<Id, Size> =
                (0..n).filter_map(|i| (next(2) == 0).then(|| (i, Size { w: next(2000), h: next(1400) }))).collect();
            let p = Problem { area, gap: next(24), floor: Size { w: 200 + next(200), h: 150 + next(100) }, min: &min };
            let s = p.solve(&t);
            check(&p, &s, n);
            assert_eq!(s, p.solve(&t), "même entrée, même disposition");
        }
    }
}
