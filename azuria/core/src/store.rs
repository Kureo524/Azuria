//! Le fichier de configuration sur le disque.
//!
//! Règle : rien de ce que l'utilisateur a écrit n'est perdu. Un fichier illisible, ou d'un ancien format, est copié à
//! côté avant d'être remplacé ; un fichier plus récent, ou que Windows refuse de lire, n'est jamais touché.
//! L'écriture passe par un fichier temporaire, puis un renommage : une coupure laisse l'ancien fichier ou le nouveau,
//! jamais une moitié.

use crate::config::{Config, ConfigError, Parsed};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
    /// Illisible : à copier à côté avant la première écriture.
    KeepFirst,
    /// À ne pas toucher, avec la raison.
    ReadOnly(String),
}

impl Store {
    /// Charge le fichier. Ne rate jamais : au pire, les réglages par défaut, avec la raison dans [`Store::notices`].
    /// Un fichier absent n'est pas créé.
    pub fn load(path: PathBuf) -> Self {
        Self::load_with(path, Config::parse)
    }

    fn load_with(path: PathBuf, parse: impl Fn(&str) -> Result<Parsed, ConfigError>) -> Self {
        // Un lien (dossier de réglages synchronisé) : on écrit dans sa cible, le renommage remplacerait le lien.
        let path = fs::canonicalize(&path).unwrap_or(path);
        let mut store =
            Self { config: Config::default(), path, seen: None, access: Access::Writable, notices: Vec::new() };
        let bytes = match read(&store.path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return store,
            Err(error) => {
                store.read_only(format!("configuration impossible à lire : {error}"));
                return store;
            }
        };
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|_| ConfigError::Invalid("le texte n'est pas en UTF-8".into()))
            .and_then(parse);
        store.seen = Some(bytes);
        match parsed {
            Ok(parsed) => {
                store.config = parsed.config;
                store.notices.extend(parsed.warnings);
                if let Some(from) = parsed.migrated_from {
                    store.migrated(from);
                }
            }
            Err(error @ ConfigError::Newer(_)) => store.read_only(error.to_string()),
            Err(error) => {
                store.access = Access::KeepFirst;
                store.notices.push(format!("{error}. Réglages par défaut ; le fichier est laissé en place"));
            }
        }
        store
    }

    /// Ce que l'utilisateur doit savoir, en clair. Vide si tout va bien.
    pub fn notices(&self) -> &[String] {
        &self.notices
    }

    /// Enregistre `config`. Refuse si le fichier ne doit pas être touché, ou s'il a changé depuis sa lecture.
    pub fn save(&mut self) -> io::Result<()> {
        if let Access::ReadOnly(why) = &self.access {
            return Err(io::Error::other(why.clone()));
        }
        if read(&self.path)? != self.seen {
            return Err(io::Error::other("configuration modifiée par un autre programme depuis sa lecture"));
        }
        if self.access == Access::KeepFirst {
            let kept = self.keep("illisible")?;
            self.notices.push(format!("ancien fichier gardé sous le nom {kept}"));
            self.access = Access::Writable;
        }
        let text = self.config.to_json();
        write_atomic(&self.path, text.as_bytes())?;
        self.seen = Some(text.into_bytes());
        Ok(())
    }

    /// Un ancien format : gardé à côté, puis réécrit. Si le disque refuse, les réglages migrés servent quand même.
    fn migrated(&mut self, from: u64) {
        let done = self.keep(&format!("format{from}")).and_then(|kept| self.save().map(|()| kept));
        self.notices.push(match done {
            Ok(kept) => format!("configuration mise à jour depuis le format {from} ; l'ancienne est gardée : {kept}"),
            Err(error) => format!("configuration du format {from} lue, mais pas mise à jour sur le disque : {error}"),
        });
    }

    fn read_only(&mut self, why: String) {
        self.notices.push(format!("{why}. Réglages par défaut ; le fichier ne sera pas modifié"));
        self.access = Access::ReadOnly(why);
    }

    /// Copie à côté le fichier tel qu'on l'a lu : `config.<label>.json`, puis `config.<label>-2.json`… Ne remplace
    /// aucune copie, et n'en refait pas une identique. Rend le nom du fichier.
    fn keep(&self, label: &str) -> io::Result<String> {
        let bytes = self.seen.as_deref().unwrap_or_default();
        for n in 1..=99 {
            let name = if n == 1 { format!("config.{label}.json") } else { format!("config.{label}-{n}.json") };
            let path = self.path.with_file_name(&name);
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return fill(file, bytes).map(|()| name).inspect_err(|_| drop(fs::remove_file(&path)));
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if read(&path)?.as_deref() == Some(bytes) {
                        return Ok(name);
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::other("trop d'anciennes copies de la configuration dans le dossier"))
    }
}

/// `None` si le fichier n'existe pas : seul ce cas vaut « première installation ».
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all() // sur le disque avant le renommage, sinon une coupure pourrait laisser un fichier vide
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    File::create(&temporary)
        .and_then(|file| fill(file, bytes))
        .and_then(|()| fs::rename(&temporary, path))
        .inspect_err(|_| drop(fs::remove_file(&temporary)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Object, parse_with};

    /// Une migration d'essai (format 1 vers 2) : aucun ancien format n'a encore été publié.
    fn load(path: &Path) -> Store {
        fn step(raw: &mut Object) -> Result<(), String> {
            let win = raw.remove("winKey").ok_or("« winKey » absent")?;
            raw.insert("keys".into(), serde_json::json!({ "windowsKey": win }));
            Ok(())
        }
        Store::load_with(path.to_owned(), |text| parse_with(text, &[step]))
    }

    #[test]
    fn an_old_file_is_migrated_on_disk_and_kept() {
        let folder = std::env::temp_dir().join(format!("azuria-store-migration-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(FILE_NAME);
        let old = r#"{"schemaVersion": 1, "winKey": true}"#;
        fs::write(&path, old).unwrap();

        let store = load(&path);
        assert!(store.config.windows_key());
        assert!(store.notices()[0].contains("depuis le format 1"), "{:?}", store.notices());
        assert_eq!(fs::read_to_string(folder.join("config.format1.json")).unwrap(), old);

        let again = load(&path);
        assert!(
            again.config.windows_key() && again.notices().is_empty(),
            "migré une seule fois : {:?}",
            again.notices()
        );
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(&folder).unwrap();
    }
}
