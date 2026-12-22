use crate::{Change, diff};

/// Lignes affichées et sélection. La sélection suit l'élément, pas la ligne ; si l'élément disparaît, elle reste à la
/// même hauteur, sur la ligne valide la plus proche.
#[derive(Clone, Debug, Default)]
pub struct Results {
    rows: Vec<usize>,
    selected: Option<usize>, // ligne
}

impl Results {
    pub fn new(rows: Vec<usize>) -> Self {
        let selected = (!rows.is_empty()).then_some(0);
        Self { rows, selected }
    }
    pub fn rows(&self) -> &[usize] {
        &self.rows
    }
    pub fn id_at(&self, row: usize) -> Option<usize> {
        self.rows.get(row).copied()
    }
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
    pub fn select(&mut self, row: usize) -> bool {
        let valid = row < self.rows.len();
        if valid {
            self.selected = Some(row);
        }
        valid
    }

    /// Étapes pour afficher `rows`, chacune avec l'état complet qui la suit. La sélection est jugée sur la transition
    /// entière : un élément déplacé (retiré puis remis ailleurs) la garde, elle ne change que s'il a disparu.
    pub fn transition(&self, rows: &[usize]) -> Vec<(Change, Results)> {
        let mut state = self.clone();
        let mut steps: Vec<_> = diff(&self.rows, rows)
            .into_iter()
            .map(|change| {
                state.apply(&change);
                (change, state.clone())
            })
            .collect();
        // Jugée sur le départ et l'arrivée, jamais sur les étapes : l'élément s'il est encore là, sinon la même hauteur.
        if let Some((_, last)) = steps.last_mut() {
            let row = self.selected.unwrap_or(0);
            let same = self.id_at(row).and_then(|id| rows.iter().position(|r| *r == id));
            last.selected = same.or(rows.len().checked_sub(1).map(|end| row.min(end)));
        }
        steps
    }

    pub fn apply(&mut self, change: &Change) {
        match change {
            Change::Remove { first, last } => {
                self.rows.drain(first..=last);
                let removed = last - first + 1;
                self.selected = match self.selected {
                    _ if self.rows.is_empty() => None,
                    Some(s) if s > *last => Some(s - removed),
                    Some(s) if s >= *first => Some((*first).min(self.rows.len() - 1)),
                    s => s,
                };
            }
            Change::Insert { first, ids } => {
                let was_empty = self.rows.is_empty();
                self.rows.splice(first..first, ids.iter().copied());
                self.selected = match self.selected {
                    Some(s) if s >= *first => Some(s + ids.len()),
                    None if was_empty => Some(0),
                    s => s,
                };
            }
        }
    }
}
