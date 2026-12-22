//! Intègre `azuria.manifest` dans l'exécutable : mise à l'échelle Per-Monitor V2 déclarée avant tout code, aucune
//! élévation demandée.

fn main() {
    println!("cargo::rerun-if-changed=azuria.manifest");
    let manifest = std::path::absolute("azuria.manifest").expect("chemin du manifeste");
    println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
}
