//! Le vrai second gardien, lancé par le vrai programme. Son Azuria est ce test, qui n'a rien caché : à la fin, il n'a rien à
//! rendre. Le premier gardien, qui prend le raccourci de secours, est joué par `session_check.py`.

use azuria_platform::guard::{Role, launch};
use azuria_platform::process::end;
use std::path::Path;
use std::time::Duration;

#[test]
fn the_second_guard_starts_through_its_launcher_and_can_be_seen_ending() {
    let program = Path::new(env!("CARGO_BIN_EXE_azuria-recovery"));
    let guard = launch(program, Role::Relief, "essai").unwrap();
    end(&guard, Duration::from_secs(5)).unwrap();
}

#[test]
fn a_program_that_is_not_a_guard_is_refused() {
    assert!(launch(Path::new("absent.exe"), Role::Relief, "essai").is_err());
    // Il finit avec un code quelconque, sans jamais se dire prêt.
    let other = std::env::var_os("ComSpec").unwrap();
    assert!(launch(Path::new(&other), Role::Relief, "essai").is_err());
}
