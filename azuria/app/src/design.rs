//! Commandes du design system (lot 1.3) : la scène interactive et la planche de rendu.
//!
//!   azuria.exe --scene [--window] [--tokens jetons.json]
//!       la scène en plein écran (ou dans une fenêtre) ; avec --tokens, chaque enregistrement du fichier l'actualise
//!   azuria.exe --render dossier [--tokens jetons.json] [--scales 1,1.25,1.5,3]
//!       chaque état rendu en PNG à chaque échelle, contrôles dans dossier/checks.json ; code 0 si tout passe
//!
//! Une échelle = un processus : Qt lit `QT_SCALE_FACTOR` une seule fois, au démarrage.

use azuria_core::health::Report;
use azuria_core::tokens::Tokens;
use azuria_platform::env;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Échelles rendues par défaut, et taille de la scène à chacune, en DIP (l'écran fait la même taille en pixels que
/// l'écran courant de cette échelle : 1920 × 1080 à 100 %, 1920 × 1080 à 125 %, etc.).
const SCALES: &[(&str, (i32, i32))] =
    &[("1", (1920, 1080)), ("1.25", (1536, 864)), ("1.5", (1280, 720)), ("3", (1280, 720))];

/// Délai d'une échelle : une planche prend une dizaine de secondes, même sans carte graphique.
const CHILD_TIMEOUT: Duration = Duration::from_secs(180);

/// Lance le fils et l'attend au plus `timeout`, puis le tue. `Ok` seulement s'il a rendu 0 à temps.
fn run_with_timeout(child: &mut Command, timeout: Duration) -> Result<String, String> {
    let mut process = child.spawn().map_err(|e| format!("lancement impossible : {e}"))?;
    let start = Instant::now();
    loop {
        match process.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(format!("{:.1} s", start.elapsed().as_secs_f64())),
            Ok(Some(status)) => {
                return Err(match status.code() {
                    Some(code) => format!("code de sortie {code}"),
                    None => "arrêté sans code de sortie".to_owned(),
                });
            }
            Ok(None) if start.elapsed() > timeout => {
                let _ = process.kill();
                let _ = process.wait();
                return Err(format!("délai de {} s dépassé, processus arrêté", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("attente impossible : {e}")),
        }
    }
}

/// Options lues après `--scene` ou `--render dossier`.
#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub window: bool,
    pub tokens: Option<PathBuf>,
    pub scales: Option<Vec<String>>,
}

/// Lit `--window`, `--tokens fichier`, `--scales a,b`. Tout autre argument est refusé.
pub fn options(args: &[&str]) -> Option<Options> {
    let mut options = Options::default();
    let mut rest = args.iter();
    while let Some(&arg) = rest.next() {
        match arg {
            "--window" => options.window = true,
            "--tokens" => options.tokens = Some(PathBuf::from(rest.next()?)),
            "--scales" => {
                let list: Vec<String> = rest.next()?.split(',').map(str::to_owned).collect();
                if list.iter().any(|s| size_at(s).is_none()) {
                    return None;
                }
                options.scales = Some(list);
            }
            _ => return None,
        }
    }
    Some(options)
}

fn size_at(scale: &str) -> Option<(i32, i32)> {
    SCALES.iter().find(|(s, _)| *s == scale).map(|(_, size)| *size)
}

/// Jetons du fichier donné, sinon ceux livrés. Un fichier invalide est refusé avec sa raison.
fn tokens(path: Option<&Path>) -> Result<Tokens, String> {
    match path {
        None => Tokens::parse(azuria_bridge::SHIPPED_TOKENS).map_err(|e| format!("jetons livrés : {e}")),
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{} : {e}", p.display()))?;
            Tokens::parse(&text).map_err(|e| format!("{} : {e}", p.display()))
        }
    }
}

/// Variables lues par Qt au démarrage. Posées par l'UCRT (voir `azuria_platform::env`), avant tout appel à Qt.
fn prepare_qt(vars: &[(&str, &str)]) {
    for (name, value) in vars {
        if let Err(code) = env::set_for_native_libraries(name, value) {
            eprintln!("azuria: {name} non posé (erreur {code})");
        }
    }
}

pub fn scene(options: &Options) -> i32 {
    let tokens = match tokens(options.tokens.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("azuria: {e}");
            return 1;
        }
    };
    prepare_qt(&[("QSG_RHI_BACKEND", "d3d11")]);
    azuria_bridge::scene(&tokens, options.tokens.clone(), options.window)
}

/// La planche à toutes les échelles demandées : un processus par échelle, un rapport commun.
pub fn render(out: &str, options: &Options) -> i32 {
    let tokens = match tokens(options.tokens.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("azuria: {e}");
            return 1;
        }
    };
    let out = PathBuf::from(out);
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("azuria: {} : {e}", out.display());
        return 1;
    }
    let mut report = Report::new();
    tokens.check_rules(&mut report);
    // Des jetons hors charte ne valent pas un rendu : refus immédiat, avant tout processus Qt. Pour regarder quand même
    // une variante hors règles, `--scene --tokens` l'affiche.
    let rules_ok = report.passed();
    // Le dossier ne garde que ce rendu : les sous-dossiers d'échelle d'un rendu précédent sont effacés, même ceux des
    // échelles non demandées. Rien d'autre n'y est touché.
    for (scale, _) in SCALES {
        let _ = std::fs::remove_dir_all(out.join(format!("{}x", scale.replace('.', "_"))));
    }
    if !rules_ok {
        return finish(&out, &report);
    }
    let default: Vec<String> = SCALES.iter().map(|(s, _)| (*s).to_owned()).collect();
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("azuria.exe"));
    for scale in options.scales.as_ref().unwrap_or(&default) {
        let dir = out.join(format!("{}x", scale.replace('.', "_")));
        let mut child = Command::new(&exe);
        child.arg("--render-one").arg(&dir).arg(scale);
        if let Some(path) = &options.tokens {
            child.arg("--tokens").arg(path);
        }
        // Un ancien rapport ne doit jamais passer pour celui de ce rendu.
        let report_file = dir.join("checks.json");
        let _ = std::fs::remove_file(&report_file);
        let outcome = run_with_timeout(&mut child, CHILD_TIMEOUT);
        let checks = std::fs::read_to_string(&report_file).ok();
        match checks.as_deref().map(serde_json::from_str::<Value>) {
            Some(Ok(value)) => {
                for c in value["checks"].as_array().into_iter().flatten() {
                    let name = format!("{scale}x · {}", c["name"].as_str().unwrap_or("?"));
                    report.check(name, c["ok"].as_bool().unwrap_or(false), c["detail"].as_str().unwrap_or(""));
                }
            }
            _ => {
                report.check(format!("{scale}x · rapport"), false, "aucun rapport lisible");
            }
        }
        report.check(format!("{scale}x · rendu terminé"), outcome.is_ok(), outcome.unwrap_or_else(|e| e));
    }
    finish(&out, &report)
}

/// Affiche les échecs, écrit le rapport commun et rend le code de sortie.
fn finish(out: &Path, report: &Report) -> i32 {
    let failed: Vec<_> = report.checks().iter().filter(|c| !c.ok).collect();
    for c in &failed {
        eprintln!("KO {} ({})", c.name, c.detail);
    }
    eprintln!("{} contrôles, {} en échec", report.checks().len(), failed.len());
    if let Err(e) = std::fs::write(out.join("checks.json"), report.to_json()) {
        eprintln!("azuria: rapport impossible à écrire : {e}");
        return 1;
    }
    i32::from(!report.passed())
}

/// Une échelle de la planche (appelé par `render`, dans son propre processus).
pub fn render_one(out: &str, scale: &str, options: &Options) -> i32 {
    let Some(size) = size_at(scale) else { return 2 };
    let tokens = match tokens(options.tokens.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("azuria: {e}");
            return 1;
        }
    };
    prepare_qt(&[
        ("QT_FORCE_STDERR_LOGGING", "1"),
        // L'échelle vient seulement de QT_SCALE_FACTOR, pas de l'écran de la machine qui rend.
        ("QT_ENABLE_HIGHDPI_SCALING", "0"),
        ("QT_SCALE_FACTOR", scale),
        // Boucle synchrone : avec la boucle à fil séparé, une fenêtre hors de l'écran perd des formes (DS-01).
        ("QSG_RENDER_LOOP", "basic"),
        ("QSG_RHI_BACKEND", "d3d11"),
    ]);
    let out = Path::new(out);
    let mut report = Report::new();
    azuria_bridge::render(&tokens, out, size, &mut report);
    if let Err(e) = std::fs::write(out.join("checks.json"), report.to_json()) {
        eprintln!("azuria: rapport impossible à écrire : {e}");
        return 1;
    }
    i32::from(!report.passed())
}

#[cfg(test)]
mod tests {
    use super::{Options, options};
    use std::path::PathBuf;

    #[test]
    fn options_are_read() {
        assert_eq!(options(&[]), Some(Options::default()));
        let read = options(&["--window", "--tokens", "t.json", "--scales", "1,3"]).unwrap();
        assert!(read.window);
        assert_eq!(read.tokens, Some(PathBuf::from("t.json")));
        assert_eq!(read.scales, Some(vec!["1".to_owned(), "3".to_owned()]));
    }

    #[test]
    fn bad_options_are_refused() {
        assert_eq!(options(&["--tokens"]), None);
        assert_eq!(options(&["--scales", "2"]), None);
        assert_eq!(options(&["--nope"]), None);
    }

    #[test]
    fn the_shipped_tokens_are_valid() {
        assert!(super::tokens(None).is_ok());
    }
}
