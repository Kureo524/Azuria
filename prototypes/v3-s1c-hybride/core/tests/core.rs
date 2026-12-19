use s1c_core::*;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

fn catalog() -> Catalog {
    Catalog::parse(include_str!("../../../v3-s1b-scene/shared/catalog.json")).unwrap()
}
fn names(c: &Catalog, ids: &[usize]) -> Vec<String> {
    ids.iter().map(|i| c.entry(*i).unwrap().name.clone()).collect()
}

#[test]
fn empty_query_gives_favorites() {
    let c = catalog();
    assert_eq!(c.len(), 240);
    assert_eq!(names(&c, &c.filter("  ")), ["Rider", "Firefox", "Azuria", "PowerShell"]);
}

#[test]
fn filter_ignores_case_and_accents_and_puts_prefixes_first() {
    let c = Catalog::parse(
        r#"{"entries":[{"name":"Le Réseau"},{"name":"RÉSEAU local"},{"name":"reseaux"},{"name":"Autre"}]}"#,
    )
    .unwrap();
    assert_eq!(names(&c, &c.filter("rés")), ["RÉSEAU local", "reseaux", "Le Réseau"]);
    assert_eq!(c.filter("RESEAU"), c.filter("réseau"));
    assert!(c.filter("zzz").is_empty());
}

#[test]
fn invalid_catalogs_are_errors() {
    for bad in ["", "{", "{}", r#"{"entries":[{"description":"x"}]}"#] {
        assert!(matches!(Catalog::parse(bad), Err(CoreError::InvalidCatalog(_))), "{bad}");
    }
}

#[test]
fn diff_reaches_the_target_for_every_pair_of_queries() {
    let c = catalog();
    let queries = ["", "n", "ne", "net", "r", "re", "rea", "zzz", "a", "e", "o", "network", ".cs", "  "];
    for a in queries {
        for b in queries {
            let (old, new) = (c.filter(a), c.filter(b));
            // Pour chaque ligne sélectionnée au départ : elle suit son élément s'il est encore là.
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
fn diff_survives_random_permutations() {
    // Générateur congruentiel : reproductible, sans dépendance.
    let mut seed = 0x2545_F491u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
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
fn selection_follows_the_item_then_the_nearest_row() {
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
}

/// Un seul test touche aux compteurs globaux : ils sont communs au processus.
#[test]
fn pool_publishes_only_the_latest_and_leaves_nothing_behind() {
    let published = Arc::new(Mutex::new(Vec::new()));
    let pool = Pool::default();
    let mut last = 0;
    for i in 0..100u64 {
        let published = published.clone();
        last = pool.submit(
            move |t| {
                // Durées décroissantes : les demandes finissent dans le désordre.
                let until = Instant::now() + Duration::from_millis((100 - i) / 10);
                while Instant::now() < until {
                    if t.is_stale() {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Some(i)
            },
            move |t, _| {
                if !t.is_stale() {
                    published.lock().unwrap().push(t.generation());
                }
            },
        );
    }
    let (tx, rx) = mpsc::channel();
    let deadline = Instant::now() + Duration::from_secs(5);
    // Toutes les tâches finies, pas seulement la première publication.
    let all_finished = || {
        while counters().finished < counters().submitted {
            assert!(Instant::now() < deadline, "tâches jamais finies");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    all_finished();
    let seen = published.lock().unwrap().clone();
    assert_eq!(seen.last(), Some(&last));
    assert!(seen.is_sorted(), "{seen:?}");

    // Deux tâches qui ignorent l'annulation et finissent à l'envers : la première, périmée, n'est jamais publiée.
    let (late, order) = (Arc::new(Mutex::new(Vec::new())), counters().disordered);
    for ms in [80, 10] {
        let late = late.clone();
        let (started, running) = mpsc::channel();
        pool.submit(
            move |_| {
                started.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(ms));
                Some(ms)
            },
            move |_, o| {
                if let Outcome::Done(ms) = o {
                    late.lock().unwrap().push(ms);
                }
            },
        );
        running.recv_timeout(Duration::from_secs(5)).unwrap(); // elle a vraiment commencé
    }
    all_finished();
    assert_eq!(*late.lock().unwrap(), [10]);
    assert_eq!(counters().disordered, order + 1);
    assert_eq!(counters().peak, WORKERS);

    pool.submit(
        |_| -> Option<()> { panic!("boum") },
        move |_, o| {
            if let Outcome::Panicked(text) = o {
                tx.send(text).unwrap();
            }
        },
    );
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "boum");

    // Destruction pendant une tâche de 10 s : le jeton la coupe tout de suite.
    pool.submit(
        |t| {
            (0..10_000).try_for_each(|_| {
                std::thread::sleep(Duration::from_millis(1));
                (!t.is_stale()).then_some(())
            })
        },
        |_, _| panic!("publication après destruction"),
    );
    std::thread::sleep(Duration::from_millis(20));
    let start = Instant::now();
    drop(pool);
    assert!(start.elapsed() < Duration::from_millis(20), "la destruction n'attend pas les tâches");
    assert!(wait_idle(Duration::from_secs(2)), "un fil survit à son propriétaire");
    let c = counters();
    assert_eq!((c.running, c.threads, c.submitted), (0, 0, c.finished));
    assert!(c.cancelled >= 100);
    assert!(c.interrupted >= 1, "au moins une tâche coupée en plein travail");
}
