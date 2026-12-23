//! La configuration de l'utilisateur : lecture, migration, écriture. Le texte seulement ; les fichiers sont dans
//! [`crate::store`].
//!
//! Format : un objet JSON avec `schemaVersion`. Chaque réglage absent prend sa valeur par défaut, et un réglage de
//! mauvais type aussi, avec un avertissement : une faute de frappe ne fait pas perdre les autres réglages. Les clés
//! inconnues sont gardées à l'écriture.

use serde_json::{Map, Value};
use std::fmt;

pub(crate) type Object = Map<String, Value>;

/// Fait passer un fichier d'une version à la suivante.
pub(crate) type Step = fn(&mut Object) -> Result<(), String>;

/// `STEPS[0]` mène de la version 1 à la version 2, et ainsi de suite. Une étape publiée ne change plus jamais.
const STEPS: &[Step] = &[];

/// Version écrite par ce programme.
pub const VERSION: u64 = version_after(STEPS);

const fn version_after(steps: &[Step]) -> u64 {
    1 + steps.len() as u64
}

/// Pourquoi un fichier ne peut pas être utilisé.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// Pas du JSON, pas un objet, version absente, ou migration impossible.
    Invalid(String),
    /// Écrit par une version plus récente d'Azuria : le lire à moitié ferait perdre des réglages.
    Newer(u64),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "configuration illisible : {why}"),
            Self::Newer(version) => {
                write!(
                    f,
                    "configuration écrite par une version plus récente d'Azuria (format {version}, ici {VERSION})"
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Les réglages. `Default` donne ceux d'une première installation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    /// L'objet lu, clés inconnues comprises.
    raw: Object,
}

/// Un fichier lu.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub config: Config,
    /// Version du fichier, s'il a fallu le migrer.
    pub migrated_from: Option<u64>,
    /// Réglages ignorés ou inconnus, en clair.
    pub warnings: Vec<String>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Parsed, ConfigError> {
        parse_with(text, STEPS)
    }

    /// La touche Windows seule ouvre Azuria. Désactivée par défaut (lot 1.6).
    pub fn windows_key(&self) -> bool {
        self.keys().and_then(|k| k.get("windowsKey")).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn set_windows_key(&mut self, on: bool) {
        let keys = self.raw.entry("keys").or_insert_with(|| Value::Object(Object::new()));
        if !keys.is_object() {
            *keys = Value::Object(Object::new());
        }
        keys["windowsKey"] = Value::Bool(on);
    }

    /// Le texte à enregistrer, à la version courante. Les clés sont triées.
    pub fn to_json(&self) -> String {
        let mut raw = self.raw.clone();
        raw.entry("schemaVersion").or_insert_with(|| VERSION.into()); // un fichier lu est déjà à la version courante
        let mut text = serde_json::to_string_pretty(&Value::Object(raw)).expect("un Value se sérialise toujours");
        text.push('\n');
        text
    }

    fn keys(&self) -> Option<&Object> {
        self.raw.get("keys").and_then(Value::as_object)
    }

    fn warnings(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (name, value) in &self.raw {
            match name.as_str() {
                "schemaVersion" => {}
                "keys" if !value.is_object() => found.push("« keys » n'est pas un objet : ignoré".to_owned()),
                "keys" => {}
                _ => found.push(format!("réglage inconnu : « {name} »")),
            }
        }
        for (name, value) in self.keys().into_iter().flatten() {
            match name.as_str() {
                "windowsKey" if !value.is_boolean() => {
                    found.push("« keys.windowsKey » doit valoir true ou false : valeur par défaut".to_owned());
                }
                "windowsKey" => {}
                _ => found.push(format!("réglage inconnu : « keys.{name} »")),
            }
        }
        found
    }
}

pub(crate) fn parse_with(text: &str, steps: &[Step]) -> Result<Parsed, ConfigError> {
    let bad = |why: String| ConfigError::Invalid(why);
    // L'endroit de la faute, pour la corriger ; le message de serde_json est en anglais.
    let place = |e: serde_json::Error| bad(format!("JSON incorrect, ligne {}, colonne {}", e.line(), e.column()));
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(place)?;
    let Value::Object(mut raw) = root else {
        return Err(bad("un objet JSON est attendu".into()));
    };
    let current = version_after(steps);
    let version = match raw.get("schemaVersion").map(Value::as_u64) {
        None => return Err(bad("« schemaVersion » absent".into())),
        Some(None | Some(0)) => return Err(bad("« schemaVersion » doit être un entier, 1 ou plus".into())),
        Some(Some(version)) if version > current => return Err(ConfigError::Newer(version)),
        Some(Some(version)) => version,
    };
    for (from, step) in (1..).zip(steps).skip_while(|(from, _)| *from < version) {
        step(&mut raw).map_err(|why| bad(format!("passage du format {from} au format {} : {why}", from + 1)))?;
        raw.insert("schemaVersion".into(), (from + 1).into());
    }
    let config = Config { raw };
    let warnings = config.warnings();
    Ok(Parsed { config, migrated_from: (version < current).then_some(version), warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deux migrations d'essai : la touche Windows était à la racine, puis s'est appelée « win ».
    fn into_keys(raw: &mut Object) -> Result<(), String> {
        let win = raw.remove("winKey").unwrap_or(Value::Bool(false));
        raw.insert("keys".into(), serde_json::json!({ "win": win }));
        Ok(())
    }

    fn rename(raw: &mut Object) -> Result<(), String> {
        let keys = raw.get_mut("keys").and_then(Value::as_object_mut).ok_or("« keys » absent")?;
        let win = keys.remove("win").ok_or("« win » absent")?;
        keys.insert("windowsKey".into(), win);
        Ok(())
    }

    const TWO: &[Step] = &[into_keys, rename];

    #[test]
    fn an_old_file_goes_through_every_step() {
        let read = parse_with(r#"{"schemaVersion": 1, "winKey": true, "mine": [1]}"#, TWO).unwrap();
        assert_eq!(read.migrated_from, Some(1));
        assert!(read.config.windows_key());
        assert_eq!(read.config.raw["schemaVersion"], 3);
        assert_eq!(read.config.raw["mine"], serde_json::json!([1]), "clé inconnue gardée");
    }

    #[test]
    fn migration_starts_at_the_version_of_the_file() {
        let read = parse_with(r#"{"schemaVersion": 2, "keys": {"win": true}}"#, TWO).unwrap();
        assert_eq!((read.migrated_from, read.config.windows_key()), (Some(2), true));
        let read = parse_with(r#"{"schemaVersion": 3, "keys": {"windowsKey": true}}"#, TWO).unwrap();
        assert_eq!((read.migrated_from, read.config.windows_key()), (None, true));
    }

    #[test]
    fn a_failed_step_names_itself() {
        let error = parse_with(r#"{"schemaVersion": 2}"#, TWO).unwrap_err().to_string();
        assert!(error.contains("format 2 au format 3") && error.contains("« keys » absent"), "{error}");
    }

    #[test]
    fn unusable_files_are_refused() {
        let invalid =
            ["", "{", "[]", "{}", r#"{"schemaVersion": 0}"#, r#"{"schemaVersion": "1"}"#, r#"{"schemaVersion": 1.5}"#];
        for text in invalid {
            assert!(matches!(Config::parse(text), Err(ConfigError::Invalid(_))), "{text}");
        }
        let error = Config::parse("{\n  \"schemaVersion\": 1,\n}").unwrap_err().to_string();
        assert!(error.contains("ligne 3"), "{error}");
        let newer = format!(r#"{{"schemaVersion": {}}}"#, VERSION + 1);
        assert_eq!(Config::parse(&newer), Err(ConfigError::Newer(VERSION + 1)));
    }

    #[test]
    fn a_wrong_setting_is_reported_and_the_rest_is_kept() {
        let read =
            Config::parse(r#"{"schemaVersion": 1, "keys": {"windowsKey": "oui", "winKey": 1}, "x": 0}"#).unwrap();
        assert!(!read.config.windows_key());
        assert_eq!(read.warnings.len(), 3, "{:?}", read.warnings);
        let read = Config::parse(r#"{"schemaVersion": 1, "keys": 3}"#).unwrap();
        assert_eq!((read.config.windows_key(), read.warnings.len()), (false, 1));
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut config = Config::parse("\u{feff}{\"schemaVersion\": 1, \"keys\": 3, \"mine\": \"é\"}").unwrap().config;
        config.set_windows_key(true);
        let read = Config::parse(&config.to_json()).unwrap();
        assert!(read.config.windows_key());
        assert_eq!(read.config.raw["mine"], "é");
        let first = Config::parse(&Config::default().to_json()).unwrap();
        assert!(!first.config.windows_key() && first.warnings.is_empty() && first.migrated_from.is_none());
    }
}
