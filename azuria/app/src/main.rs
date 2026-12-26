//! Azuria, environnement de bureau pour Windows 11.
//!
//!   azuria.exe                          lance Azuria : cadre de chaque écran, barres des tâches masquées, jusqu'à `--quit`
//!   azuria.exe --quit                   ferme l'Azuria de cette session et attend sa fin
//!   azuria.exe --version                écrit la version sur la sortie standard
//!   azuria.exe --config fichier.json    contrôle ce fichier de configuration, sans le modifier ; code 1 et la liste des
//!                                       défauts s'il y en a
//!   azuria.exe --selftest sortie.json   contrôle le programme livré et écrit le rapport ; code 0 si tout est bon
//!   azuria.exe --scene | --render ...   scène et planche du design system (voir design.rs)
//!   azuria.exe --bridge-test sortie.json   autotest du pont, E1 à E5 (version de test seulement : `--features selftest`)
//!
//! Sous-système Windows : pas de console à soi. Les commandes écrivent dans celle d'où elles sont lancées ; le lancement
//! normal ne s'y relie pas, car la fermer arrêterait Azuria.
//! Codes de sortie : 0 réussite, 1 contrôle ou chargement en échec (ou rapport non écrit), 2 arguments invalides,
//! 3 déjà lancé, ou rien à fermer.

#![windows_subsystem = "windows"]

use azuria_core::config::Config;
use azuria_core::health::Report;
use azuria_core::store::{FILE_NAME, Store};
use azuria_platform::desktop::{self, Quit};
use azuria_platform::instance::{APP_LOCK, Acquired, SingleInstance};
use azuria_platform::keys::Asked;
use azuria_platform::{console, dpi, env, folders, instance};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Écrit une ligne sur la sortie d'erreur. Contrairement à `eprintln!`, une sortie fermée n'arrête pas le programme : Azuria vit
/// plus longtemps que ce qui l'a lancée.
macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), $($text)*);
    }};
}

mod design;
mod frame;
mod keys;
mod session;

const USAGE: &str = "usage : azuria.exe [--quit | --version | --config fichier.json | --selftest sortie.json | --scene [--window] [--tokens jetons.json] \
                     | --render dossier [--tokens jetons.json] [--scales 1,1.25,1.5,3]]";

fn main() {
    std::process::exit(run(std::env::args().skip(1).collect()));
}

fn run(args: Vec<String>) -> i32 {
    // Ni le lancement normal ni la scène : ils durent, et fermer la console les arrêterait.
    if args.first().is_some_and(|command| command != "--scene") {
        console::attach();
    }
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => launch(),
        ["--version"] => {
            println!("{} {}", azuria_core::NAME, azuria_core::version());
            0
        }
        ["--quit"] => quit(),
        ["--config", path] if !path.starts_with("--") => config(path),
        ["--selftest", out] => selftest(out),
        ["--scene", rest @ ..] => with_options(rest, design::scene),
        ["--render", out, rest @ ..] if !out.starts_with("--") => with_options(rest, |o| design::render(out, o)),
        ["--render-one", out, scale, rest @ ..] => with_options(rest, |o| design::render_one(out, scale, o)),
        #[cfg(feature = "selftest")]
        ["--bridge-test", out] => bridge_test(out),
        _ => {
            say!("{USAGE}");
            2
        }
    }
}

fn with_options(rest: &[&str], command: impl FnOnce(&design::Options) -> i32) -> i32 {
    match design::options(rest) {
        Some(options) => command(&options),
        None => {
            say!("{USAGE}");
            2
        }
    }
}

fn launch() -> i32 {
    let _lock = match SingleInstance::acquire(APP_LOCK) {
        Ok(Acquired::First(lock)) => lock,
        Ok(Acquired::AlreadyRunning) => {
            say!("azuria: déjà lancé dans cette session");
            return 3;
        }
        Err(error) => {
            say!("azuria: verrou d'instance impossible : {error}");
            return 1;
        }
    };
    // Avant Qt : l'interface lira ces réglages. Rien n'arrête le lancement, un fichier abîmé donne les réglages par défaut.
    let config = match folders::settings() {
        Ok(folder) => {
            let store = Store::load(folder.join(FILE_NAME));
            tell(SETTINGS, store.notices());
            store.config
        }
        Err(error) => {
            say!("azuria: dossier des réglages introuvable, réglages par défaut : {error}");
            Config::default()
        }
    };
    let mut report = Report::new();
    let Some(mut interface) = azuria_bridge::Interface::load(&mut report) else {
        say!("{}", report.to_json());
        return 1;
    };
    // Le cadre vit sur son fil : une interface occupée ne le retient pas. S'il s'arrête, sur `--quit` ou sur une erreur,
    // Azuria s'arrête avec lui ; il est attendu avant la destruction de Qt, qu'il appelle.
    let frame = match frame::Frame::start(azuria_bridge::quit) {
        Ok(frame) => frame,
        Err(error) => {
            say!("azuria: cadre impossible : {error}");
            return 1;
        }
    };
    // Barres masquées ou non, Azuria sert : une session impossible n'arrête pas le lancement.
    let session = session::Session::start();
    if let Err(error) = &session {
        say!("azuria: barres des tâches laissées en place : {error}");
    }
    let keys = keys::Keys::start(config.key_rules(), asked);
    if let Err(error) = &keys {
        say!("azuria: raccourcis clavier indisponibles : {error}");
    }
    let code = interface.exec();
    // Le bureau d'abord : c'est ce qui compte le plus si la suite se passe mal.
    if let Ok(session) = session {
        session.finish();
    }
    if let Err(error) = keys.and_then(keys::Keys::finish) {
        say!("azuria: le clavier s'est arrêté : {error}");
    }
    match frame.finish() {
        Ok(()) => code,
        Err(error) => {
            say!("azuria: le cadre s'est arrêté : {error}");
            1
        }
    }
}

/// L'utilisateur demande le lanceur. Il arrive au lot 1.7 : jusque-là, la demande est seulement dite.
fn asked(by: Asked) {
    let key = match by {
        Asked::Shortcut => "Ctrl+Alt+Espace",
        Asked::WindowsKey => "touche Windows",
    };
    say!("azuria: lanceur demandé ({key})");
}

/// Ferme l'Azuria de cette session. Le code dit si le bureau est vraiment rendu.
fn quit() -> i32 {
    quit_code(desktop::quit_running(APP_LOCK, Duration::from_secs(10)))
}

fn quit_code(result: instance::Result<Quit>) -> i32 {
    match result {
        Ok(Quit::Done) => 0,
        Ok(Quit::NotRunning) => {
            say!("azuria: aucun Azuria lancé dans cette session");
            3
        }
        Ok(Quit::StillRunning) => {
            say!("azuria: Azuria est encore là après 10 s");
            1
        }
        Err(error) => {
            say!("azuria: fermeture impossible : {error}");
            1
        }
    }
}

/// Le fichier lu au lancement, tel qu'on l'écrit dans un message : le vrai chemin contient le nom de l'utilisateur.
const SETTINGS: &str = r"%APPDATA%\Azuria\config.json";

/// Contrôle un fichier de configuration, sans le modifier.
fn config(path: &str) -> i32 {
    if !std::path::Path::new(path).exists() {
        say!("azuria: {path} : fichier introuvable");
        return 1;
    }
    let notices = Store::check(path.into());
    tell(path, &notices);
    if notices.is_empty() {
        println!("configuration correcte");
    }
    i32::from(!notices.is_empty())
}

fn tell(file: &str, notices: &[String]) {
    for notice in notices {
        say!("azuria: {file} : {notice}");
    }
}

/// Contrôle le programme tel qu'il est livré : manifeste, verrou, Qt, module QML, pont. Le rapport est écrit même en
/// cas d'échec, pour être lu par la CI ; si Qt s'arrête sur une erreur fatale, un rapport provisoire en échec reste.
fn selftest(out: &str) -> i32 {
    // Sous-système Windows : sans cette variable, Qt envoie ses alertes (erreurs QML comprises) au débogueur, et un échec
    // serait muet. Posée par l'UCRT, que Qt lit (voir azuria_platform::env), avant tout appel à Qt.
    if let Err(code) = env::set_for_native_libraries("QT_FORCE_STDERR_LOGGING", "1") {
        say!("azuria: QT_FORCE_STDERR_LOGGING non posé (erreur {code}) : les alertes de Qt resteront muettes");
    }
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
    recovery_check(&mut report);

    // Rapport provisoire : si Qt s'arrête sur une erreur fatale (plugin de plateforme absent, par exemple), c'est lui
    // qui reste, en échec, au lieu d'aucun rapport.
    let mut provisional = report.clone();
    provisional.check("Qt rend la main", false, "arrêt pendant le démarrage de Qt ou le chargement de l'interface");
    if !write_report(out, &provisional) {
        return 1;
    }
    drop(azuria_bridge::Interface::load(&mut report));
    if !write_report(out, &report) {
        return 1;
    }
    i32::from(!report.passed())
}

/// Autotest du pont (version de test). Même discipline que `selftest` : alertes de Qt visibles, rapport provisoire en
/// échec écrit avant Qt (le testeur de modèle arrête le processus à la première incohérence).
#[cfg(feature = "selftest")]
fn bridge_test(out: &str) -> i32 {
    if let Err(code) = env::set_for_native_libraries("QT_FORCE_STDERR_LOGGING", "1") {
        say!("azuria: QT_FORCE_STDERR_LOGGING non posé (erreur {code}) : les alertes de Qt resteront muettes");
    }
    let mut provisional = Report::new();
    provisional.check("autotest du pont terminé", false, "arrêt pendant l'autotest (testeur de modèle, panique, Qt)");
    if !write_report(out, &provisional) {
        return 1;
    }
    let started = std::time::Instant::now();
    let mut report = Report::new();
    azuria_bridge::bridge_test(&mut report);
    let failed: Vec<_> = report.checks().iter().filter(|c| !c.ok).collect();
    for c in &failed {
        say!("KO {} ({})", c.name, c.detail);
    }
    say!("{} contrôles, {} en échec, {:.1} s", report.checks().len(), failed.len(), started.elapsed().as_secs_f64());
    if !write_report(out, &report) {
        return 1;
    }
    i32::from(!report.passed())
}

/// Écrit le rapport. En cas d'échec, le rapport part sur la sortie d'erreur pour ne pas être perdu ; le chemin n'est pas
/// répété (il peut contenir le nom de l'utilisateur).
fn write_report(out: &str, report: &Report) -> bool {
    match std::fs::write(out, report.to_json()) {
        Ok(()) => true,
        Err(error) => {
            say!("azuria: rapport impossible à écrire : {error}");
            say!("{}", report.to_json());
            false
        }
    }
}

/// Résultat d'une prise de verrou, en clair.
fn describe(result: &instance::Result<Acquired>) -> String {
    match result {
        Ok(Acquired::First(_)) => "verrou pris".into(),
        Ok(Acquired::AlreadyRunning) => "déjà pris : lancement refusé".into(),
        Err(error) => format!("erreur Windows : {error}"),
    }
}

/// Le programme de secours est livré et se lance. L'argument est inconnu exprès : il répond 2 sans rien faire.
fn recovery_check(report: &mut Report) {
    let answer = std::env::current_exe().and_then(|me| {
        Command::new(me.with_file_name(azuria_recovery::PROGRAM)).arg("--check").stderr(Stdio::null()).status()
    });
    let observed = match &answer {
        Ok(status) => format!("code {}", status.code().unwrap_or(-1)),
        Err(error) => error.to_string(),
    };
    report.check("programme de secours présent", answer.is_ok_and(|status| status.code() == Some(2)), observed);
}

/// Le verrou d'instance, sur un nom propre à ce contrôle : une vraie session Azuria ouverte ne le fausse pas.
fn instance_checks(report: &mut Report) {
    let name = format!("Azuria.SelfTest.{}", std::process::id());
    let first = SingleInstance::acquire(&name);
    let first_ok = matches!(first, Ok(Acquired::First(_)));
    report.check("verrou d'instance : premier lancement", first_ok, describe(&first));
    let second = SingleInstance::acquire(&name);
    let refused = matches!(second, Ok(Acquired::AlreadyRunning));
    report.check("verrou d'instance : second lancement refusé", refused, describe(&second));
}

#[cfg(test)]
mod tests {
    use super::{Quit, quit_code, run};

    #[test]
    fn unknown_arguments_are_refused() {
        assert_eq!(run(vec!["--nope".into()]), 2);
        assert_eq!(run(vec!["--selftest".into()]), 2);
        assert_eq!(run(vec!["--config".into()]), 2);
        assert_eq!(run(vec!["--render".into()]), 2);
        assert_eq!(run(vec!["--render".into(), "--window".into()]), 2);
        assert_eq!(run(vec!["--scene".into(), "--tokens".into()]), 2);
    }

    #[test]
    fn quitting_succeeds_only_when_azuria_is_gone() {
        assert_eq!([Quit::Done, Quit::StillRunning, Quit::NotRunning].map(|quit| quit_code(Ok(quit))), [0, 1, 3]);
    }

    #[test]
    fn version_succeeds() {
        assert_eq!(run(vec!["--version".into()]), 0);
    }
}
