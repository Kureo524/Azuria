//! Le fichier de configuration sur le disque. Bibliothèque standard seulement : ni Qt, ni appel propre à Windows.
//!
//! Règle : rien de ce que l'utilisateur a écrit n'est perdu. Un fichier illisible, ou d'un ancien format, est copié à
//! côté avant d'être remplacé, et sans copie il n'est pas remplacé ; un fichier plus récent, ou que le système refuse de
//! lire, n'est jamais touché. L'écriture passe par un fichier temporaire, puis un renommage : une coupure laisse
//! l'ancien fichier ou le nouveau, jamais une moitié.

use crate::config::{Config, ConfigError, Parsed};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Nom du fichier dans le dossier d'Azuria.
pub const FILE_NAME: &str = "config.json";

/// La configuration chargée, et ce qu'on a le droit de faire de son fichier.
#[derive(Debug)]
pub struct Store {
    pub config: Config,
    path: PathBuf,
    /// Le fichier tel qu'on l'a lu ou écrit en dernier. `None` : il n'existait pas.
    seen: Option<Vec<u8>>,
    access: Access,
    notices: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Access {
    Writable,
    /// À copier à côté avant la prochaine écriture, sous ce nom (`config.<nom>.json`).
    KeepFirst(String),
    /// À ne pas toucher, avec la raison.
    ReadOnly(String),
}

impl Store {
    /// Charge le fichier, et le met à jour sur le disque s'il est d'un ancien format. Ne rate jamais : au pire, les
    /// réglages par défaut, avec la raison dans [`Store::notices`]. Un fichier absent n'est pas créé.
    pub fn load(path: PathBuf) -> Self {
        Self::load_with(path, Config::parse)
    }

    /// Lit le fichier sans jamais écrire, et rend ce qui ne va pas.
    pub fn check(path: PathBuf) -> Vec<String> {
        Self::check_with(path, Config::parse)
    }

    fn check_with(path: PathBuf, parse: impl Fn(&str) -> Result<Parsed, ConfigError>) -> Vec<String> {
        Self::open(path, parse).0.notices
    }

    fn load_with(path: PathBuf, parse: impl Fn(&str) -> Result<Parsed, ConfigError>) -> Self {
        let (mut store, old) = Self::open(path, parse);
        if let Some(from) = old {
            // Si le disque refuse, les réglages migrés servent quand même, et la copie reste due avant toute écriture.
            let notice = match store.write() {
                Ok(kept) => {
                    let kept = kept.unwrap_or_default();
                    format!("configuration mise à jour depuis le format {from} ; l'ancienne est gardée : {kept}")
                }
                Err(error) => {
                    let why = plain(&error);
                    format!("configuration du format {from} lue, mais pas mise à jour sur le disque : {why}")
                }
            };
            store.notices.push(notice);
        }
        store
    }

    /// Lit le fichier. Rend aussi son format, s'il est ancien.
    fn open(path: PathBuf, parse: impl Fn(&str) -> Result<Parsed, ConfigError>) -> (Self, Option<u64>) {
        let mut store =
            Self { config: Config::default(), path, seen: None, access: Access::Writable, notices: Vec::new() };
        // Un lien (dossier de réglages synchronisé) : on écrit dans sa cible, le renommage remplacerait le lien.
        match fs::canonicalize(&store.path) {
            Ok(target) => store.path = target,
            Err(_) if fs::symlink_metadata(&store.path).is_ok_and(|m| m.is_symlink()) => {
                store.read_only("la configuration est un lien vers un fichier introuvable".into());
                return (store, None);
            }
            Err(_) => {} // absent, ou refusé : la lecture le dira
        }
        let bytes = match read_patiently(&store.path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return (store, None),
            Err(error) => {
                store.read_only(format!("configuration impossible à lire : {}", plain(&error)));
                return (store, None);
            }
        };
        // Un zéro : de l'UTF-16 sans marque, que `from_utf8` accepterait.
        let text = std::str::from_utf8(&bytes).ok().filter(|text| !text.contains('\0'));
        let not_utf8 = "le texte n'est pas en UTF-8 (Bloc-notes : Enregistrer sous, encodage UTF-8)";
        let parsed = text.ok_or_else(|| ConfigError::Invalid(not_utf8.into())).and_then(parse);
        store.seen = Some(bytes);
        let mut old = None;
        match parsed {
            Ok(parsed) => {
                store.config = parsed.config;
                store.notices.extend(parsed.warnings);
                old = parsed.migrated_from;
                if let Some(from) = old {
                    store.access = Access::KeepFirst(format!("format{from}"));
                } else if parsed.damaged {
                    store.access = Access::KeepFirst("illisible".into());
                }
            }
            Err(error @ ConfigError::Newer(_)) => store.read_only(error.to_string()),
            Err(error) => {
                store.access = Access::KeepFirst("illisible".into());
                store.notices.push(format!("{error}. Réglages par défaut ; le fichier est laissé en place"));
            }
        }
        (store, old)
    }

    /// Ce que l'utilisateur doit savoir, en clair. Vide si tout va bien.
    pub fn notices(&self) -> &[String] {
        &self.notices
    }

    /// Enregistre `config`. Refuse si le fichier ne doit pas être touché, s'il a changé depuis sa lecture, ou si la copie
    /// qu'il faut en garder est impossible.
    pub fn save(&mut self) -> io::Result<()> {
        if let Some(kept) = self.write()? {
            self.notices.push(format!("ancien fichier gardé sous le nom {kept}"));
        }
        Ok(())
    }

    /// Écrit, et rend le nom de la copie gardée s'il en fallait une.
    fn write(&mut self) -> io::Result<Option<String>> {
        let kept = match &self.access {
            Access::ReadOnly(why) => return Err(io::Error::other(why.clone())),
            Access::Writable => None,
            Access::KeepFirst(label) => {
                self.unchanged()?; // inutile de copier un fichier qu'on ne remplacera pas
                Some(self.keep(label)?)
            }
        };
        let text = self.config.to_json();
        self.replace(text.as_bytes())?;
        self.seen = Some(text.into_bytes());
        self.access = Access::Writable;
        Ok(kept)
    }

    fn read_only(&mut self, why: String) {
        self.notices.push(format!("{why}. Réglages par défaut ; le fichier ne sera pas modifié"));
        self.access = Access::ReadOnly(why);
    }

    fn unchanged(&self) -> io::Result<()> {
        if read(&self.path)? == self.seen {
            return Ok(());
        }
        Err(io::Error::other("configuration modifiée par un autre programme depuis sa lecture"))
    }

    /// Copie à côté le fichier tel qu'on l'a lu : `config.<label>.json`, puis `config.<label>-2.json`… Ne remplace
    /// aucune copie, et n'en refait pas une identique. Rend le nom du fichier.
    fn keep(&self, label: &str) -> io::Result<String> {
        let bytes = self.seen.as_deref().unwrap_or_default();
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy();
        for n in 1..=99 {
            let name = if n == 1 { format!("{stem}.{label}.json") } else { format!("{stem}.{label}-{n}.json") };
            let path = self.path.with_file_name(&name);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return fill(file, bytes).map(|()| name).inspect_err(|_| drop(fs::remove_file(&path)));
                }
                // Une copie qu'on ne peut pas relire n'est peut-être pas la nôtre : nom suivant.
                Err(_) if fs::symlink_metadata(&path).is_ok() => {
                    if read(&path).is_ok_and(|copy| copy.as_deref() == Some(bytes)) {
                        return Ok(name);
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("trop d'anciennes copies de la configuration dans le dossier"))
    }

    /// Remplace le fichier d'un coup. Il est relu juste avant le renommage : un autre programme a pu l'écrire pendant la
    /// préparation. Le nom du temporaire est fixe (une seule instance écrit), donc un reste de coupure est réutilisé.
    fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = self.path.with_extension("json.tmp");
        File::create(&temporary)
            .and_then(|file| fill(file, bytes))
            .and_then(|()| self.unchanged())
            .and_then(|()| fs::rename(&temporary, &self.path))
            .inspect_err(|_| drop(fs::remove_file(&temporary)))
    }
}

/// Le message du système, sans le point ni « (os error 5) » que Rust ajoute.
fn plain(error: &io::Error) -> String {
    let text = error.to_string();
    text.split(" (os error").next().unwrap_or_default().trim_end_matches('.').to_owned()
}

/// `None` si le fichier n'existe pas : seul ce cas vaut « première installation ».
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Un antivirus ou une synchronisation peut tenir le fichier un instant : trois essais avant de renoncer.
fn read_patiently(path: &Path) -> io::Result<Option<Vec<u8>>> {
    for _ in 0..2 {
        if let Ok(found) = read(path) {
            return Ok(found);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    read(path)
}

fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all() // sur le disque avant le renommage, sinon une coupure pourrait laisser un fichier vide
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Object, parse_with};

    const OLD: &str = r#"{"schemaVersion": 1, "winKey": true}"#;

    /// Lit avec une migration d'essai (format 1 vers 2) : aucun ancien format n'a encore été publié.
    fn parse_two(text: &str) -> Result<Parsed, ConfigError> {
        fn step(raw: &mut Object) -> Result<(), String> {
            let win = raw.remove("winKey").ok_or("« winKey » absent")?;
            raw.insert("keys".into(), serde_json::json!({ "windowsKey": win }));
            Ok(())
        }
        parse_with(text, &[step])
    }

    struct Folder(PathBuf);

    impl Folder {
        /// Un dossier à soi avec un fichier à l'ancien format, effacé à la fin.
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!("azuria-store-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join(FILE_NAME), OLD).unwrap();
            Self(path)
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.0.join(name)).unwrap()
        }

        fn load(&self) -> Store {
            Store::load_with(self.0.join(FILE_NAME), parse_two)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_old_file_is_migrated_on_disk_and_kept() {
        let folder = Folder::new("migration");
        let store = folder.load();
        assert!(store.config.windows_key());
        assert!(store.notices()[0].contains("depuis le format 1"), "{:?}", store.notices());
        assert!(store.notices()[0].contains("config.format1.json"), "{:?}", store.notices());
        assert_eq!(folder.read("config.format1.json"), OLD);

        let again = folder.load();
        assert!(again.config.windows_key() && again.notices().is_empty(), "une seule fois : {:?}", again.notices());
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2);
    }

    #[test]
    fn a_check_does_not_migrate() {
        let folder = Folder::new("check");
        assert!(Store::check_with(folder.0.join(FILE_NAME), parse_two).is_empty());
        assert_eq!((folder.read(FILE_NAME).as_str(), fs::read_dir(&folder.0).unwrap().count()), (OLD, 1));
    }

    #[test]
    fn an_old_file_is_never_replaced_without_its_copy() {
        let folder = Folder::new("nocopy");
        // Tous les noms de copie sont pris par des dossiers : la copie échoue au lancement, puis à l'enregistrement.
        let name = |n| if n == 1 { "config.format1.json".into() } else { format!("config.format1-{n}.json") };
        (1..=99).for_each(|n| fs::create_dir(folder.0.join(name(n))).unwrap());
        let mut store = folder.load();
        assert!(store.config.windows_key(), "les réglages migrés servent quand même");
        assert!(store.notices()[0].contains("pas mise à jour"), "{:?}", store.notices());
        assert!(store.save().is_err());
        assert_eq!(folder.read(FILE_NAME), OLD);

        // Une place se libère : la copie due est faite, puis le fichier est remplacé.
        fs::remove_dir(folder.0.join(name(7))).unwrap();
        store.save().unwrap();
        assert_eq!(folder.read(&name(7)), OLD);
        assert!(folder.read(FILE_NAME).contains("windowsKey"));
    }

    #[test]
    fn a_change_made_while_writing_is_not_overwritten() {
        let folder = Folder::new("race");
        let store = folder.load();
        fs::write(folder.0.join(FILE_NAME), "écrit entre-temps").unwrap();
        assert!(store.replace(b"{}").is_err()); // sans le premier contrôle : celui d'avant le renommage doit suffire
        assert_eq!(folder.read(FILE_NAME), "écrit entre-temps");
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 2, "temporaire effacé");
    }
}
