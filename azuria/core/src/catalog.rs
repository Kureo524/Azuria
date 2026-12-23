//! Le catalogue du launcher : des entrées nommées, des favoris, et un filtre sans casse ni accents.
//!
//! L'identifiant d'une entrée est son rang dans le catalogue, stable pendant toute la session. Le filtre rend des
//! identifiants, jamais des copies : le pont traduit un identifiant en valeurs à la demande.

use serde_json::Value;
use std::fmt;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Une erreur que l'interface peut afficher telle quelle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// Fichier illisible ou incomplet, avec la raison.
    Invalid(String),
    /// Aucune entrée affichée à cette ligne.
    NoSuchRow(i64),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "catalogue invalide : {why}"),
            Self::NoSuchRow(row) => write!(f, "aucun élément à la ligne {row}"),
        }
    }
}

impl std::error::Error for CatalogError {}

/// Une entrée du catalogue. Le nom est obligatoire, le reste peut être vide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub kind: String,
    folded: String,
}

/// Le texte tel que le filtre le compare : sans casse ni accents (« Réseau » et « reseau » sont égaux).
pub fn fold(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalog {
    entries: Vec<Entry>,
    favorites: Vec<usize>,
}

impl Catalog {
    /// Lit un catalogue : `{"schemaVersion": 1, "favorites": [noms], "entries": [{"name", "description", "icon",
    /// "kind"}]}`. Un favori qui ne nomme aucune entrée est une erreur : il disparaîtrait sans bruit.
    pub fn parse(text: &str) -> Result<Self, CatalogError> {
        let bad = |why: String| CatalogError::Invalid(why);
        let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| bad(e.to_string()))?;
        match root.get("schemaVersion").and_then(Value::as_u64) {
            Some(1) => {}
            other => return Err(bad(format!("schemaVersion 1 attendu, trouvé {other:?}"))),
        }
        let list = root.get("entries").and_then(Value::as_array).ok_or_else(|| bad("« entries » absent".into()))?;
        let entries = list
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let text = |key: &str| e.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
                let name = e.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty());
                let name = name.ok_or_else(|| bad(format!("entrée {i} sans nom")))?.to_owned();
                Ok(Entry {
                    folded: fold(&name),
                    name,
                    description: text("description"),
                    icon: text("icon"),
                    kind: text("kind"),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut favorites = Vec::new();
        for name in root.get("favorites").and_then(Value::as_array).into_iter().flatten() {
            let name = name.as_str().ok_or_else(|| bad("favori qui n'est pas un nom".into()))?;
            let id = entries.iter().position(|e| e.name == name);
            let id = id.ok_or_else(|| bad(format!("favori inconnu : {name}")))?;
            if !favorites.contains(&id) {
                favorites.push(id);
            }
        }
        Ok(Self { entries, favorites })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entry(&self, id: usize) -> Option<&Entry> {
        self.entries.get(id)
    }

    pub fn is_favorite(&self, id: usize) -> bool {
        self.favorites.contains(&id)
    }

    /// Ajoute l'entrée en fin de favoris, ou l'en retire. Faux si l'identifiant n'existe pas.
    pub fn toggle_favorite(&mut self, id: usize) -> bool {
        if id >= self.entries.len() {
            return false;
        }
        match self.favorites.iter().position(|f| *f == id) {
            Some(at) => drop(self.favorites.remove(at)),
            None => self.favorites.push(id),
        }
        true
    }

    /// Requête vide : les favoris, dans leur ordre. Sinon : les noms qui commencent par la requête, puis ceux qui la
    /// contiennent, chacun dans l'ordre du catalogue.
    pub fn filter(&self, query: &str) -> Vec<usize> {
        self.filter_while(query, || true).unwrap_or_default()
    }

    /// Même filtre, abandonné (`None`) dès que `keep_going` répond non. Consulté toutes les 64 entrées.
    pub fn filter_while(&self, query: &str, keep_going: impl Fn() -> bool) -> Option<Vec<usize>> {
        let wanted = fold(query.trim());
        if wanted.is_empty() {
            return Some(self.favorites.clone());
        }
        let (mut starts, mut contains) = (Vec::new(), Vec::new());
        for (id, entry) in self.entries.iter().enumerate() {
            if id % 64 == 0 && !keep_going() {
                return None;
            }
            match entry.folded.find(&wanted) {
                Some(0) => starts.push(id),
                Some(_) => contains.push(id),
                None => {}
            }
        }
        starts.extend(contains);
        Some(starts)
    }
}
