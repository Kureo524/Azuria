//! Catalogue, filtre, différence de listes et sélection : tout ce que le launcher décide sans Qt.

use azuria_core::catalog::{Catalog, CatalogError, fold};
use azuria_core::listdiff::{Change, diff};
use azuria_core::results::Results;

const DEMO: &str = include_str!("data/catalog.json");

fn demo() -> Catalog {
    Catalog::parse(DEMO).unwrap()
}

fn names(catalog: &Catalog, ids: &[usize]) -> Vec<String> {
    ids.iter().map(|i| catalog.entry(*i).unwrap().name.clone()).collect()
}

#[test]
fn the_demo_catalog_reads_and_an_empty_query_gives_the_favorites() {
    let c = demo();
    assert_eq!(c.len(), 240);
    assert_eq!(names(&c, &c.filter("  ")), ["Rider", "Firefox", "Azuria", "PowerShell"]);
}

#[test]
fn the_filter_ignores_case_and_accents_and_puts_prefixes_first() {
    let c = Catalog::parse(
        r#"{"schemaVersion":1,"entries":[{"name":"Le Réseau"},{"name":"RÉSEAU local"},{"name":"reseaux"},{"name":"Autre"}]}"#,
    )
    .unwrap();
    assert_eq!(names(&c, &c.filter("rés")), ["RÉSEAU local", "reseaux", "Le Réseau"]);
    assert_eq!(c.filter("RESEAU"), c.filter("réseau"));
    assert!(c.filter("zzz").is_empty());
    assert_eq!(fold("Éé Œ"), "ee œ");
}

#[test]
fn a_cancelled_filter_stops() {
    let c = demo();
    assert_eq!(c.filter_while("e", || false), None);
    assert_eq!(c.filter_while("e", || true), Some(c.filter("e")));
}

#[test]
fn invalid_catalogs_are_refused_with_a_reason() {
    let cases = [
        ("", "EOF"),
        ("{}", "schemaVersion"),
        (r#"{"schemaVersion":2,"entries":[]}"#, "schemaVersion"),
        (r#"{"schemaVersion":1}"#, "entries"),
        (r#"{"schemaVersion":1,"entries":[{"description":"x"}]}"#, "sans nom"),
        (r#"{"schemaVersion":1,"entries":[{"name":"  "}]}"#, "sans nom"),
        (r#"{"schemaVersion":1,"favorites":["Absent"],"entries":[{"name":"A"}]}"#, "favori inconnu : Absent"),
        (r#"{"schemaVersion":1,"favorites":[3],"entries":[{"name":"A"}]}"#, "pas un nom"),
    ];
    for (text, why) in cases {
        match Catalog::parse(text) {
            Err(CatalogError::Invalid(reason)) => assert!(reason.contains(why), "{text} : {reason}"),
            other => panic!("{text} : {other:?}"),
        }
    }
    assert!(Catalog::parse(&format!("\u{feff}{DEMO}")).is_ok(), "une marque d'ordre des octets est acceptée");
}

#[test]
fn favorites_are_added_at_the_end_and_removed_in_place() {
    let mut c = demo();
    let powershell = c.filter("powershell")[0];
    assert!(c.toggle_favorite(powershell));
    assert_eq!(names(&c, &c.filter("")), ["Rider", "Firefox", "Azuria"]);
    assert!(c.toggle_favorite(powershell));
    assert_eq!(names(&c, &c.filter("")), ["Rider", "Firefox", "Azuria", "PowerShell"]);
    assert!(!c.toggle_favorite(99_999));
    assert_eq!(CatalogError::NoSuchRow(7).to_string(), "aucun élément à la ligne 7");
}

#[test]
fn every_transition_between_queries_reaches_its_target_and_keeps_the_selection() {
    let c = demo();
    let queries = ["", "n", "ne", "net", "r", "re", "rea", "zzz", "a", "e", "o", "network", ".cs", "  "];
    for a in queries {
        for b in queries {
            let (old, new) = (c.filter(a), c.filter(b));
            for row in 0..old.len().max(1) {
                let mut r = Results::new(old.clone());
                r.select(row);
                for (_, next) in r.transition(&new) {
                    assert!(next.selected().is_none_or(|s| s < next.rows().len()));
                    r = next;
                }
                assert_eq!(r.rows(), new, "{a:?} -> {b:?}");
                assert_eq!(r.selected().is_some(), !new.is_empty());
                let same = old.get(row).and_then(|id| new.iter().position(|n| n == id));
                let expected = same.or(new.len().checked_sub(1).map(|end| row.min(end)));
                assert_eq!(r.selected(), expected, "{a:?} -> {b:?}, ligne {row}");
            }
        }
    }
    assert!(diff(&[1, 2, 3], &[1, 2, 3]).is_empty());
}

#[test]
fn the_diff_survives_random_permutations() {
    // Générateur congruentiel : reproductible, sans dépendance.
    let mut seed = 0x2545_F491_u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    for _ in 0..2000 {
        let mut pick = || {
            let mut v: Vec<usize> = (0..12).filter(|_| next(2) == 0).collect();
            for i in (1..v.len()).rev() {
                v.swap(i, next(i + 1));
            }
            v
        };
        let (old, new) = (pick(), pick());
        let mut r = Results::new(old.clone());
        diff(&old, &new).iter().for_each(|c| r.apply(c));
        assert_eq!(r.rows(), new, "{old:?} -> {new:?}");
    }
}

#[test]
fn the_selection_follows_its_item_then_the_nearest_row() {
    let mut r = Results::new(vec![10, 11, 12, 13]);
    assert!(r.select(2));
    assert!(!r.select(9));
    r.apply(&Change::Insert { first: 0, ids: vec![7, 8] });
    assert_eq!(r.id_at(r.selected().unwrap()), Some(12));
    r.apply(&Change::Remove { first: 4, last: 4 }); // la ligne sélectionnée disparaît
    assert_eq!(r.id_at(r.selected().unwrap()), Some(13));
    r.apply(&Change::Remove { first: 4, last: 4 }); // c'était la dernière
    assert_eq!(r.id_at(r.selected().unwrap()), Some(11));
    r.apply(&Change::Remove { first: 0, last: 3 });
    assert_eq!(r.selected(), None);
    r.apply(&Change::Insert { first: 0, ids: vec![5] });
    assert_eq!(r.selected(), Some(0), "une liste qui se remplit sélectionne sa première ligne");
}
