//! Le manifeste d'Azuria, pour les mêmes raisons : vrais pixels avant tout code, aucune élévation demandée.

fn main() {
    println!("cargo::rerun-if-changed=../app/azuria.manifest");
    let manifest = std::path::absolute("../app/azuria.manifest").expect("chemin du manifeste");
    println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
}
