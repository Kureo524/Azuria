//! Passer d'une liste affichée à une autre par des modifications ciblées, comme les attend une vue Qt : retirer et
//! insérer des plages, sans jamais tout remettre à zéro.

use std::collections::{HashMap, HashSet};

/// Une modification, à appliquer dans l'ordre rendu. Plages incluses, `[first, last]`, comme chez Qt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Remove { first: usize, last: usize },
    Insert { first: usize, ids: Vec<usize> },
}

/// Les modifications qui mènent de `old` à `new` (identifiants uniques dans chaque liste). La plus longue suite
/// d'éléments dont l'ordre ne change pas reste en place. Les retraits d'abord, de la fin vers le début, puis les
/// insertions, du début vers la fin : chaque position est juste au moment où elle est appliquée.
pub fn diff(old: &[usize], new: &[usize]) -> Vec<Change> {
    let position: HashMap<usize, usize> = old.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let in_old: Vec<usize> = new.iter().filter_map(|id| position.get(id).copied()).collect();
    let kept: HashSet<usize> = longest_increasing(&in_old).into_iter().map(|at| old[at]).collect();

    let mut changes = Vec::new();
    let mut end = old.len();
    while end > 0 {
        if kept.contains(&old[end - 1]) {
            end -= 1;
            continue;
        }
        let mut start = end - 1;
        while start > 0 && !kept.contains(&old[start - 1]) {
            start -= 1;
        }
        changes.push(Change::Remove { first: start, last: end - 1 });
        end = start;
    }
    let mut i = 0;
    while i < new.len() {
        let start = i;
        while i < new.len() && !kept.contains(&new[i]) {
            i += 1;
        }
        if i > start {
            changes.push(Change::Insert { first: start, ids: new[start..i].to_vec() });
        }
        i += 1;
    }
    changes
}

/// Plus longue sous-suite strictement croissante de `values`, en O(n log n).
fn longest_increasing(values: &[usize]) -> Vec<usize> {
    let mut tails: Vec<usize> = Vec::new(); // indices dans `values`
    let mut previous = vec![None; values.len()];
    for i in 0..values.len() {
        let at = tails.partition_point(|&t| values[t] < values[i]);
        if at > 0 {
            previous[i] = Some(tails[at - 1]);
        }
        if at == tails.len() {
            tails.push(i);
        } else {
            tails[at] = i;
        }
    }
    let mut out = Vec::with_capacity(tails.len());
    let mut cursor = tails.last().copied();
    while let Some(i) = cursor {
        out.push(values[i]);
        cursor = previous[i];
    }
    out.reverse();
    out
}
