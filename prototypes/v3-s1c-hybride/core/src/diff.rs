/// Modification ciblée d'une liste, à appliquer dans l'ordre. Plages [first, last] incluses, comme Qt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Remove { first: usize, last: usize },
    Insert { first: usize, ids: Vec<usize> },
}

/// Passe de `old` à `new` (identifiants uniques) en gardant en place la plus longue suite d'éléments dont l'ordre ne
/// change pas. Les retraits d'abord, de la fin vers le début, puis les insertions, du début vers la fin.
pub fn diff(old: &[usize], new: &[usize]) -> Vec<Change> {
    let old_pos: std::collections::HashMap<usize, usize> = old.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let kept: std::collections::HashSet<usize> =
        longest_increasing(&new.iter().filter_map(|id| old_pos.get(id).copied()).collect::<Vec<_>>())
            .into_iter()
            .map(|pos| old[pos])
            .collect();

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

/// Plus longue sous-suite strictement croissante, en O(n log n).
fn longest_increasing(v: &[usize]) -> Vec<usize> {
    let mut tails: Vec<usize> = Vec::new(); // indices dans v
    let mut previous = vec![None; v.len()];
    for i in 0..v.len() {
        let at = tails.partition_point(|&t| v[t] < v[i]);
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
        out.push(v[i]);
        cursor = previous[i];
    }
    out.reverse();
    out
}
