//! La configuration de l'utilisateur : lecture, migration, écriture. Le texte seulement ; les fichiers sont dans
//! [`crate::store`].
//!
//! Format : un objet JSON avec `schemaVersion`. Chaque réglage absent prend sa valeur par défaut, et un réglage de
//! mauvais type aussi, avec un avertissement : une faute de frappe ne fait pas perdre les autres réglages. Les clés
//! inconnues sont gardées à l'écriture. Un nom écrit deux fois est une erreur : une des deux valeurs serait perdue.

use crate::keys::{Reach, Rule, Rules};
use serde_core::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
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
    /// Un groupe de réglages est inutilisable : changer un réglage remplacerait ce que l'utilisateur y a écrit.
    pub damaged: bool,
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

    /// Ce qu'Azuria écoute, règles par application (`keys.apps`) et par jeu (`keys.games`) comprises. Une valeur fausse vaut
    /// « off » : une faute de frappe ne doit pas faire perdre une protection.
    pub fn key_rules(&self) -> Rules {
        let list = |group: &str| -> Vec<Rule> {
            let found = self.keys().and_then(|keys| keys.get(group)).and_then(Value::as_object);
            let rule = |(name, value): (&String, &Value)| (name.clone(), reach(value).unwrap_or(Reach::Off));
            found.into_iter().flatten().map(rule).collect()
        };
        Rules { windows_key: self.windows_key(), apps: list("apps"), games: list("games") }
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
                "keys" if !value.is_object() => {
                    found.push("« keys » doit contenir des réglages entre { et } : ignoré pour l'instant".to_owned());
                }
                "keys" => {}
                _ => found.push(unknown("", name, &["schemaVersion", "keys"])),
            }
        }
        for (name, value) in self.keys().into_iter().flatten() {
            match name.as_str() {
                "windowsKey" if !value.is_boolean() => {
                    found.push("« keys.windowsKey » doit valoir true ou false : false pour l'instant".to_owned());
                }
                "windowsKey" => {}
                "apps" | "games" => match value.as_object() {
                    None => found.push(format!(
                        "« keys.{name} » doit contenir des règles entre {{ et }}, comme {{ \"jeu.exe\": \"off\" }} : ignoré pour \
                         l'instant"
                    )),
                    Some(rules) => {
                        found.extend(rules.iter().flat_map(|(program, value)| rule(name, program, value)));
                        let names: Vec<String> = rules.keys().map(|program| program.to_lowercase()).collect();
                        for (_, program) in names.iter().enumerate().filter(|(i, program)| names[..*i].contains(program)) {
                            let program = program.escape_debug();
                            found
                                .push(format!("« keys.{name} » : {program} a deux règles, la plus discrète est suivie"));
                        }
                    }
                },
                _ => found.push(unknown("keys.", name, &["windowsKey", "apps", "games"])),
            }
        }
        found
    }
}

fn reach(value: &Value) -> Option<Reach> {
    Reach::parse(value.as_str()?)
}

/// Ce qui ne va pas dans une règle.
fn rule(group: &str, program: &str, value: &Value) -> Vec<String> {
    let place = format!("« keys.{group}.{} »", program.escape_debug());
    let mut found = Vec::new();
    if reach(value).is_none() {
        found.push(format!("{place} doit valoir \"full\", \"shortcut\" ou \"off\" : \"off\" pour l'instant"));
    }
    if group == "games" && reach(value) == Some(Reach::Full) {
        found.push(format!("{place} : \"full\" ne change rien pour un jeu"));
    }
    if !program.to_lowercase().ends_with(".exe") || program.contains(['/', '\\', '*', '?']) {
        found.push(format!("{place} n'est pas un nom de programme comme \"jeu.exe\" : cette règle ne servira jamais"));
    }
    found
}

/// Un nom inconnu, avec celui qui lui ressemble à la casse près. Les caractères de contrôle sont échappés : un nom ne peut
/// pas fabriquer une fausse ligne de message.
fn unknown(group: &str, name: &str, known: &[&str]) -> String {
    let close = known.iter().find(|k| k.eq_ignore_ascii_case(name));
    let hint = close.map(|k| format!(" (vouliez-vous dire « {group}{k} » ?)")).unwrap_or_default();
    format!("réglage inconnu, ignoré : « {group}{} »{hint}", name.escape_debug())
}

pub(crate) fn parse_with(text: &str, steps: &[Step]) -> Result<Parsed, ConfigError> {
    let bad = |why: String| ConfigError::Invalid(why);
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Err(bad("le fichier est vide".into()));
    }
    // L'endroit de la faute, pour la corriger ; le message de serde_json est en anglais.
    let place = |e: serde_json::Error| {
        let text = e.to_string();
        let what = if e.is_data() {
            text.rsplit_once(" at line").map_or(text.as_str(), |(what, _)| what)
        } else {
            "faute d'écriture (souvent une virgule, un guillemet ou une accolade)"
        };
        bad(format!("{what}, vers la ligne {}, colonne {}", e.line(), e.column()))
    };
    let Unique(root) = serde_json::from_str(text).map_err(place)?;
    let Value::Object(mut raw) = root else {
        return Err(bad("les réglages doivent être entre { et }".into()));
    };
    let current = version_after(steps);
    let version = match raw.get("schemaVersion").map(Value::as_u64) {
        None => return Err(bad(format!("il manque « \"schemaVersion\": {current} »"))),
        Some(None | Some(0)) => return Err(bad("« schemaVersion » doit être un nombre entier, 1 ou plus".into())),
        Some(Some(version)) if version > current => return Err(ConfigError::Newer(version)),
        Some(Some(version)) => version,
    };
    for (from, step) in (1..).zip(steps).skip_while(|(from, _)| *from < version) {
        step(&mut raw).map_err(|why| bad(format!("passage du format {from} au format {} : {why}", from + 1)))?;
        raw.insert("schemaVersion".into(), (from + 1).into());
    }
    let config = Config { raw };
    let (warnings, damaged) = (config.warnings(), config.raw.get("keys").is_some_and(|keys| !keys.is_object()));
    Ok(Parsed { config, migrated_from: (version < current).then_some(version), warnings, damaged })
}

/// Un `Value` qui refuse un nom écrit deux fois ; `serde_json` garderait le dernier sans rien dire.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(UniqueVisitor).map(Unique)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("une valeur JSON")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut list = Vec::new();
        while let Some(Unique(value)) = from.next_element()? {
            list.push(value);
        }
        Ok(list.into())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Value, A::Error> {
        let mut object = Object::new();
        while let Some((name, Unique(value))) = from.next_entry::<String, Unique>()? {
            if object.contains_key(&name) {
                return Err(A::Error::custom(format_args!("« {} » est écrit deux fois", name.escape_debug())));
            }
            object.insert(name, value);
        }
        Ok(object.into())
    }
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
        let twice = "{\"schemaVersion\": 1,\n \"keys\": {\"windowsKey\": true},\n \"keys\": {}}";
        let error = Config::parse(twice).unwrap_err().to_string();
        assert!(error.contains("« keys » est écrit deux fois, vers la ligne 3"), "{error}");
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
        assert_eq!((read.config.windows_key(), read.warnings.len(), read.damaged), (false, 1, true));
        let read = Config::parse("{\"schemaVersion\": 1, \"keys\": {\"WindowsKey\": true}, \"a\\nb\": 0}").unwrap();
        assert!(
            read.warnings.iter().any(|w| w.contains("vouliez-vous dire « keys.windowsKey »")),
            "{:?}",
            read.warnings
        );
        assert!(read.warnings.iter().all(|w| !w.contains('\n')), "{:?}", read.warnings);
    }

    #[test]
    fn key_rules_are_read_and_a_wrong_one_protects() {
        let text = r#"{"schemaVersion": 1, "keys": {"windowsKey": true,
            "apps": {"mstsc.exe": "off", "vlc.exe": "full"}, "games": {"jeu.exe": "shortcut", "autre.exe": "ouf"}}}"#;
        let read = Config::parse(text).unwrap();
        let rules = read.config.key_rules();
        assert!(rules.windows_key);
        assert_eq!(rules.apps, [("mstsc.exe".into(), Reach::Off), ("vlc.exe".into(), Reach::Full)]);
        assert_eq!(rules.games, [("autre.exe".into(), Reach::Off), ("jeu.exe".into(), Reach::Shortcut)]);
        assert_eq!(read.warnings.len(), 1, "{:?}", read.warnings);
        assert!(read.warnings[0].contains("keys.games.autre.exe"), "{:?}", read.warnings);

        let text = r#"{"schemaVersion": 1, "keys": {"apps": [], "games": {"C:\\jeu.exe": "off", "jeu": "full", "*.exe": "off",
            "a.exe": "off", "A.exe": "shortcut"}, "Apps": 1}}"#;
        let read = Config::parse(text).unwrap();
        assert_eq!(read.warnings.len(), 7, "{:?}", read.warnings);
        assert!(read.warnings.iter().any(|w| w.contains("vouliez-vous dire « keys.apps »")), "{:?}", read.warnings);
        assert_eq!(Config::default().key_rules(), Rules::default());
    }

    #[test]
    fn every_kind_of_unknown_value_is_kept() {
        let text = r#"{"schemaVersion": 1, "x": [null, true, -3, 7, 1.5, "é", {"y": []}]}"#;
        let config = Config::parse(text).unwrap().config;
        assert_eq!(
            serde_json::from_str::<Value>(&config.to_json()).unwrap(),
            serde_json::from_str::<Value>(text).unwrap()
        );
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
