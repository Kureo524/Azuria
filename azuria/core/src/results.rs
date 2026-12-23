//! Les lignes affichées par le launcher et la sélection.
//!
//! La sélection suit l'élément, pas la ligne. Si l'élément disparaît, elle reste à la même hauteur, sur la ligne valide
//! la plus proche ; une liste vide n'a pas de sélection.

use crate::listdiff::{Change, diff};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    rows: Vec<usize>,
    selected: Option<usize>, // une ligne
}

impl Results {
    /// Des lignes neuves, la première sélectionnée.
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

    /// Sélectionne une ligne existante. Faux, et rien ne change, sinon.
    pub fn select(&mut self, row: usize) -> bool {
        let valid = row < self.rows.len();
        if valid {
            self.selected = Some(row);
        }
        valid
    }

    /// Les étapes qui mènent à `rows`, chacune avec l'état complet qui la suit : le pont annonce la modification à Qt,
    /// installe l'état, puis termine l'annonce, sans calcul entre les deux.
    ///
    /// La sélection finale est jugée sur le départ et l'arrivée, pas étape par étape : un élément déplacé (retiré puis
    /// remis ailleurs) la garde.
    pub fn transition(&self, rows: &[usize]) -> Vec<(Change, Results)> {
        let mut state = self.clone();
        let mut steps: Vec<_> = diff(&self.rows, rows)
            .into_iter()
            .map(|change| {
                state.apply(&change);
                (change, state.clone())
            })
            .collect();
        if let Some((_, last)) = steps.last_mut() {
            let row = self.selected.unwrap_or(0);
            let same = self.id_at(row).and_then(|id| rows.iter().position(|r| *r == id));
            last.selected = same.or(rows.len().checked_sub(1).map(|end| row.min(end)));
        }
        steps
    }

    /// Applique une modification, en gardant une sélection valide.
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
