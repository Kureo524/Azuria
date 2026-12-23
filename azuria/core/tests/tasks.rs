//! Tâches de fond. Un seul test : les compteurs sont communs au processus, deux tests en parallèle se mélangeraient.

use azuria_core::tasks::{Outcome, Pool, WORKERS, counters, wait_idle};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

#[test]
fn only_the_latest_is_published_and_nothing_is_left_behind() {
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
    let deadline = Instant::now() + Duration::from_secs(5);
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
            move |_, outcome| {
                if let Outcome::Done(ms) = outcome {
                    late.lock().unwrap().push(ms);
                }
            },
        );
        running.recv_timeout(Duration::from_secs(5)).unwrap(); // elle a vraiment commencé
    }
    all_finished();
    assert_eq!(*late.lock().unwrap(), [10]);
    assert_eq!(counters().disordered, order + 1);
    assert_eq!(counters().peak, WORKERS, "concurrence bornée et atteinte");

    // Une panique dans la tâche est rendue comme un résultat, pas comme un arrêt.
    let (tx, rx) = mpsc::channel();
    pool.submit(
        |_| -> Option<()> { panic!("boum") },
        move |_, outcome| {
            if let Outcome::Panicked(text) = outcome {
                tx.send(text).unwrap();
            }
        },
    );
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), "boum");

    // Périmée, une tâche qui panique n'est pas publiée non plus.
    let (tx, rx) = mpsc::channel();
    let (started, running) = mpsc::channel();
    pool.submit(
        move |t| -> Option<()> {
            started.send(()).unwrap();
            while !t.is_stale() {
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("boum périmé")
        },
        move |_, _| tx.send(()).unwrap(),
    );
    running.recv_timeout(Duration::from_secs(5)).unwrap();
    pool.cancel();
    // `publish` est détruit sans avoir servi : le canal se ferme, sans message.
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Err(mpsc::RecvTimeoutError::Disconnected));

    // Destruction pendant une tâche de 10 s : le jeton la coupe tout de suite, et rien n'est publié.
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
