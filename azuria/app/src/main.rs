//! Azuria, environnement de bureau pour Windows 11.
//!
//!   azuria.exe                          lance Azuria (le socle charge l'interface et s'arrête : rien à afficher avant
//!                                       le cadre, lot 1.4)
//!   azuria.exe --version                écrit la version sur la sortie standard
//!   azuria.exe --selftest sortie.json   contrôle le programme livré et écrit le rapport ; code 0 si tout est bon
//!
//! Sous-système Windows : pas de console. La sortie standard n'est visible que redirigée (`> fichier`).
//! Codes de sortie : 0 réussite, 1 contrôle ou chargement en échec, 2 arguments invalides, 3 déjà lancé.

#![windows_subsystem = "windows"]

use azuria_core::health::Report;
use azuria_platform::dpi;
use azuria_platform::instance::{APP_LOCK, Acquired, SingleInstance};

const USAGE: &str = "usage : azuria.exe [--version | --selftest sortie.json]";

fn main() {
    std::process::exit(run(std::env::args().skip(1).collect()));
}

fn run(args: Vec<String>) -> i32 {
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => launch(),
        ["--version"] => {
            println!("{} {}", azuria_core::NAME, azuria_core::version());
            0
        }
        ["--selftest", out] => selftest(out),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

fn launch() -> i32 {
    let _lock = match SingleInstance::acquire(APP_LOCK) {
        Ok(Acquired::First(lock)) => lock,
        Ok(Acquired::AlreadyRunning) => {
            eprintln!("azuria: déjà lancé dans cette session");
            return 3;
        }
        Err(error) => {
            eprintln!("azuria: verrou d'instance impossible : {error}");
            return 1;
        }
    };
    let mut report = Report::new();
    let code = azuria_bridge::run(&mut report);
    if code != 0 {
        eprintln!("{}", report.to_json());
    }
    code
}

/// Contrôle le programme tel qu'il est livré : manifeste, verrou, Qt, module QML, pont. Le rapport est écrit même en
/// cas d'échec, pour être lu par la CI.
fn selftest(out: &str) -> i32 {
    // Sous-système Windows : sans cette variable, Qt envoie ses alertes (erreurs QML comprises) au débogueur, et un échec
    // en CI serait muet. Posée avant tout appel à Qt.
    // SAFETY: un seul fil existe à ce stade (avant Qt et avant tout fil lancé par nous) : aucune lecture concurrente.
    unsafe { std::env::set_var("QT_FORCE_STDERR_LOGGING", "1") };
    let mut report = Report::new();
    // Contrôle fait avant la création de QGuiApplication : il voit le manifeste, pas un réglage posé par Qt.
    let per_monitor = dpi::is_per_monitor_v2();
    let observed = if per_monitor {
        "Per-Monitor V2 actif avant Qt"
    } else {
        "Per-Monitor V2 absent : manifeste non pris en compte"
    };
    report.check("mise à l'échelle Per-Monitor V2", per_monitor, observed);
    instance_checks(&mut report);
    azuria_bridge::run(&mut report);
    if let Err(error) = std::fs::write(out, report.to_json()) {
        eprintln!("azuria: rapport impossible à écrire dans {out} : {error}");
        return 1;
    }
    i32::from(!report.passed())
}

/// Le verrou d'instance, sur un nom propre à ce contrôle : une vraie session Azuria ouverte ne le fausse pas.
fn instance_checks(report: &mut Report) {
    let name = format!("Azuria.SelfTest.{}", std::process::id());
    let first = SingleInstance::acquire(&name);
    let first_ok = matches!(first, Ok(Acquired::First(_)));
    report.check("verrou d'instance : premier lancement", first_ok, format!("{first:?}"));
    let second = SingleInstance::acquire(&name);
    let refused = matches!(second, Ok(Acquired::AlreadyRunning));
    report.check("verrou d'instance : second lancement refusé", refused, format!("{second:?}"));
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn unknown_arguments_are_refused() {
        assert_eq!(run(vec!["--nope".into()]), 2);
        assert_eq!(run(vec!["--selftest".into()]), 2);
    }

    #[test]
    fn version_succeeds() {
        assert_eq!(run(vec!["--version".into()]), 0);
    }
}
