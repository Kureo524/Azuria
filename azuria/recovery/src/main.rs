//! Rend le bureau de Windows : ses barres des tâches.
//!
//!   azuria-recovery.exe        secours manuel, d'un double-clic : ferme Azuria, même bloquée, et rend le bureau
//!
//! Modes internes, lancés par Azuria (voir `azuria_platform::guard`) : `--guard` et `--relief`, les deux gardiens ;
//! `--watch`, le second une fois détaché. Suivent : poignée d'Azuria, poignée de l'événement « prêt », nom de la session.
//!
//! Programme à part, sans Qt : il se lance vite, tient peu de place, et marche même si Azuria ne démarre plus.
//! Codes de sortie : 0 bureau rendu, 1 échec, 2 arguments invalides.

#![windows_subsystem = "windows"]

use azuria_platform::desktop::{self, Quit};
use azuria_platform::guard::{self, Orders, Role};
use azuria_platform::{console, instance::APP_LOCK, process};
use azuria_recovery::{Desk, Restored};
use std::time::Duration;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&arguments.iter().map(String::as_str).collect::<Vec<_>>()));
}

fn run(arguments: &[&str]) -> i32 {
    if arguments.is_empty() {
        console::attach();
        return rescue();
    }
    let [mode, azuria, ready, owner] = arguments else { return usage() };
    let (Ok(azuria), Ok(ready)) = (azuria.parse(), ready.parse()) else { return usage() };
    let orders = Orders { azuria, ready };
    match (*mode, Role::parse(mode)) {
        (_, Some(Role::Relief)) => guard::detach(orders, owner),
        (_, Some(Role::Rescue)) => keep(orders, true, owner),
        ("--watch", _) => keep(orders, false, owner),
        _ => usage(),
    }
}

fn usage() -> i32 {
    console::attach();
    eprintln!("usage : azuria-recovery.exe (sans argument : ferme Azuria et rend le bureau de Windows)");
    2
}

/// Attend la fin d'Azuria, puis rend son bureau. Fin normale : elle l'a déjà rendu, il n'y a rien à faire.
fn keep(orders: Orders, hot_key: bool, owner: &str) -> i32 {
    if guard::wait(orders, hot_key).is_err() {
        return 1;
    }
    let restored = Desk::of_the_user().map(|desk| desk.restore_within(Some(owner), Duration::from_secs(60)));
    i32::from(!matches!(restored, Ok(Restored::Done | Restored::NotOurs)))
}

fn rescue() -> i32 {
    let failed = |why: String| {
        console::tell("Azuria, secours", &why);
        1
    };
    let desk = match Desk::of_the_user() {
        Ok(desk) => desk,
        Err(error) => return failed(error),
    };
    // Avant l'ordre : une Azuria à moitié bloquée perd sa fenêtre en le recevant, et on ne la retrouverait plus.
    let azuria = desktop::running().or_else(|| process::open(&desk.owner()?));
    let asked = desktop::quit_running(APP_LOCK, Duration::from_secs(3));
    let closed = match (&asked, azuria) {
        (Ok(Quit::Done | Quit::NotRunning), _) => Ok(()),
        (_, Some(azuria)) => process::end(&azuria, Duration::from_secs(3)).map_err(|error| error.to_string()),
        (Err(error), None) => Err(error.to_string()),
        (Ok(Quit::StillRunning), None) => Err("elle ne répond pas".into()),
    };
    // Fermée normalement, elle a tout rendu : ne plus toucher à rien. Sinon, les barres comptent plus qu'elle : elles sont
    // rendues même si elle résiste, et elle renonce alors à les cacher.
    let restored = if matches!(asked, Ok(Quit::Done)) && !desk.pending() {
        Restored::NotOurs
    } else {
        desk.restore_within(None, Duration::from_secs(5))
    };
    if restored == Restored::NotYet {
        return failed("Les barres des tâches n'ont pas pu être rendues. L'Explorateur Windows est-il lancé ?".into());
    }
    match closed {
        Ok(()) => 0,
        Err(error) => failed(format!(
            "Les barres des tâches sont rendues, mais Azuria n'a pas pu être fermée : {error}\n\n\
             Si elle a été lancée en administrateur, lancer ce programme en administrateur."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn unknown_orders_are_refused_without_touching_anything() {
        for arguments in [&["--guard"][..], &["--nope", "1", "2", "a"], &["--guard", "x", "2", "a"], &["--help"]] {
            assert_eq!(run(arguments), 2, "{arguments:?}");
        }
        assert_eq!(run(&["--guard", "0", "0", "a"]), 1, "des poignées nulles");
    }
}
