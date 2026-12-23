//! La configuration sur un vrai disque : première installation, fichier illisible, plus récent, modifié ailleurs.

use azuria_core::config::VERSION;
use azuria_core::store::{FILE_NAME, Store};
use std::fs;
use std::path::PathBuf;

/// Un dossier à soi, effacé à la fin.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("azuria-store-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn with(tag: &str, content: impl AsRef<[u8]>) -> Self {
        let folder = Self::new(tag);
        fs::write(folder.file(), content).unwrap();
        folder
    }

    fn file(&self) -> PathBuf {
        self.0.join(FILE_NAME)
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_first_start_writes_nothing_until_a_setting_changes() {
    let folder = Folder::new("first");
    let mut store = Store::load(folder.0.join("Azuria").join(FILE_NAME));
    assert!(store.notices().is_empty() && !store.config.windows_key());
    assert!(folder.names().is_empty());
    store.config.set_windows_key(true);
    store.save().unwrap();
    assert!(Store::load(folder.0.join("Azuria").join(FILE_NAME)).config.windows_key());
    assert_eq!(fs::read_dir(folder.0.join("Azuria")).unwrap().count(), 1, "aucun fichier temporaire oublié");
}

#[test]
fn an_unreadable_file_is_reported_and_kept() {
    let broken = r#"{"schemaVersion": 1, "keys": {"windowsKey": true"#;
    let folder = Folder::with("broken", broken);
    let mut store = Store::load(folder.file());
    assert_eq!(store.notices().len(), 1);
    assert!(store.notices()[0].contains("illisible"), "{:?}", store.notices());
    assert_eq!(
        (folder.read(FILE_NAME).as_str(), folder.names().len()),
        (broken, 1),
        "laissé en place, pour le réparer"
    );
    store.save().unwrap();
    store.save().unwrap();
    assert_eq!(folder.names(), ["config.illisible.json", FILE_NAME]);
    assert_eq!(folder.read("config.illisible.json"), broken);
    assert!(Store::load(folder.file()).notices().is_empty());
}

#[test]
fn an_older_copy_is_never_replaced() {
    let folder = Folder::with("copies", "un");
    Store::load(folder.file()).save().unwrap();
    fs::write(folder.file(), "deux").unwrap();
    Store::load(folder.file()).save().unwrap();
    fs::write(folder.file(), "deux").unwrap();
    Store::load(folder.file()).save().unwrap();
    assert_eq!(folder.names(), ["config.illisible-2.json", "config.illisible.json", FILE_NAME]);
    assert_eq!(
        (folder.read("config.illisible.json"), folder.read("config.illisible-2.json")),
        ("un".into(), "deux".into())
    );
}

#[test]
fn text_that_is_not_utf8_is_unreadable_not_lost() {
    let folder = Folder::with("latin", [b'{', 0xe9, b'}']);
    let mut store = Store::load(folder.file());
    assert!(store.notices()[0].contains("UTF-8"));
    store.save().unwrap();
    assert_eq!(fs::read(folder.0.join("config.illisible.json")).unwrap(), [b'{', 0xe9, b'}']);
}

#[test]
fn a_newer_file_is_never_touched() {
    let newer = format!(r#"{{"schemaVersion": {}, "keys": {{"windowsKey": true}}}}"#, VERSION + 1);
    let folder = Folder::with("newer", &newer);
    let mut store = Store::load(folder.file());
    assert!(store.notices()[0].contains("plus récente") && !store.config.windows_key());
    assert!(store.save().is_err());
    assert_eq!((folder.read(FILE_NAME), folder.names().len()), (newer, 1));
}

#[test]
fn a_change_made_elsewhere_is_not_overwritten() {
    let folder = Folder::new("elsewhere");
    let mut store = Store::load(folder.file());
    fs::write(folder.file(), "écrit à la main").unwrap();
    assert!(store.save().is_err());
    assert_eq!(folder.read(FILE_NAME), "écrit à la main");
}

#[test]
fn a_setting_written_twice_is_kept_aside() {
    let twice = r#"{"schemaVersion": 1, "keys": {"windowsKey": true}, "keys": {"a": 1}}"#;
    let folder = Folder::with("twice", twice);
    let mut store = Store::load(folder.file());
    assert!(store.notices()[0].contains("deux fois"), "{:?}", store.notices());
    store.save().unwrap();
    assert_eq!(folder.read("config.illisible.json"), twice);
}

#[test]
fn a_damaged_group_is_reported_and_kept_aside() {
    let damaged = r#"{"schemaVersion": 1, "keys": ["windowsKey"]}"#;
    let folder = Folder::with("damaged", damaged);
    let mut store = Store::load(folder.file());
    assert_eq!(store.notices().len(), 1, "l'avertissement de lecture est transmis");
    store.config.set_windows_key(true);
    store.save().unwrap();
    assert_eq!(folder.read("config.illisible.json"), damaged);
}

#[test]
fn the_file_is_replaced_never_rewritten() {
    let folder = Folder::with("replace", r#"{"schemaVersion": 1, "mine": 1}"#);
    let mut store = Store::load(folder.file());
    let mut open = fs::File::open(folder.file()).unwrap();
    store.config.set_windows_key(true);
    store.save().unwrap();
    // Qui avait ouvert l'ancien fichier le lit encore en entier : il n'a pas été modifié sur place.
    let mut text = String::new();
    std::io::Read::read_to_string(&mut open, &mut text).unwrap();
    assert_eq!(text, r#"{"schemaVersion": 1, "mine": 1}"#);
    assert!(folder.read(FILE_NAME).contains("windowsKey"));
}

#[cfg(windows)]
#[test]
fn a_refused_replacement_leaves_everything_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::with("refused", r#"{"schemaVersion": 1}"#);
    let mut store = Store::load(folder.file());
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(folder.file()).unwrap(); // lecture seule partagée
    assert!(store.save().is_err());
    assert_eq!((folder.read(FILE_NAME).as_str(), folder.names().len()), (r#"{"schemaVersion": 1}"#, 1));
    drop(held);
    store.save().unwrap();
}

/// Un lien vers un fichier. Faux si le système le refuse (Windows, hors mode développeur).
fn link(target: &std::path::Path, at: &std::path::Path) -> bool {
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(target, at);
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, at);
    if let Err(error) = &made {
        eprintln!("essai des liens sauté : {error}");
    }
    made.is_ok()
}

#[test]
fn a_link_is_followed_and_never_replaced() {
    let folder = Folder::new("link");
    let target = folder.0.join("ailleurs.json");
    if !link(&target, &folder.file()) {
        return;
    }
    let mut store = Store::load(folder.file()); // la cible n'existe pas : ce n'est pas une première installation
    assert!(store.notices()[0].contains("lien"), "{:?}", store.notices());
    assert!(store.save().is_err());
    fs::write(&target, r#"{"schemaVersion": 1}"#).unwrap();
    let mut store = Store::load(folder.file());
    store.config.set_windows_key(true);
    store.save().unwrap();
    assert!(fs::symlink_metadata(folder.file()).unwrap().is_symlink());
    assert!(fs::read_to_string(&target).unwrap().contains("windowsKey"));
}

#[test]
fn a_copy_is_named_after_its_file() {
    let folder = Folder::new("named");
    let file = folder.0.join("autre.json");
    fs::write(&file, "abîmé").unwrap();
    Store::load(file).save().unwrap();
    assert_eq!(folder.names(), ["autre.illisible.json", "autre.json"]);
}

#[test]
fn a_check_never_writes() {
    let folder = Folder::with("check", "abîmé");
    assert_eq!(Store::check(folder.file()).len(), 1);
    assert_eq!((folder.read(FILE_NAME).as_str(), folder.names().len()), ("abîmé", 1));
}

#[test]
fn a_file_that_cannot_be_read_is_not_a_first_start() {
    let folder = Folder::new("folder");
    fs::create_dir(folder.file()).unwrap(); // un dossier à la place du fichier : la lecture échoue sur tout système
    let mut store = Store::load(folder.file());
    assert!(store.notices()[0].contains("impossible à lire"), "{:?}", store.notices());
    assert!(store.save().is_err());
    assert!(folder.file().is_dir());
}
