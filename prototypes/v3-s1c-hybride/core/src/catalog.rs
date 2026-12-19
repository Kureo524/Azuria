use std::fmt;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoreError {
    InvalidCatalog(String),
    NoSuchRow(usize),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::InvalidCatalog(why) => write!(f, "catalogue invalide : {why}"),
            Self::NoSuchRow(row) => write!(f, "aucun élément à la ligne {row}"),
        }
    }
}

impl std::error::Error for CoreError {}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub kind: String,
    folded: String,
}

/// Sans casse ni accents.
pub fn fold(s: &str) -> String {
    s.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

/// L'identifiant d'une entrée est son rang dans le catalogue : il est stable pendant toute la session.
#[derive(Clone, Debug)]
pub struct Catalog {
    entries: Vec<Entry>,
    favorites: Vec<usize>,
}

impl Catalog {
    pub fn parse(json: &str) -> Result<Self, CoreError> {
        let bad = |why: &str| CoreError::InvalidCatalog(why.into());
        let json: serde_json::Value = serde_json::from_str(json).map_err(|e| bad(&e.to_string()))?;
        let list = json["entries"].as_array().ok_or_else(|| bad("« entries » absent"))?;
        let entries = list
            .iter()
            .map(|e| {
                let text = |key: &str| e[key].as_str().unwrap_or_default().to_string();
                let name = e["name"].as_str().ok_or_else(|| bad("entrée sans nom"))?.to_string();
                Ok(Entry {
                    folded: fold(&name),
                    name,
                    description: text("description"),
                    icon: text("icon"),
                    kind: text("kind"),
                })
            })
            .collect::<Result<Vec<_>, CoreError>>()?;
        // Favoris de la maquette Launcher 01.
        let favorites = ["Rider", "Firefox", "Azuria", "PowerShell"]
            .iter()
            .filter_map(|n| entries.iter().position(|e| e.name == *n))
            .collect();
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
    pub fn toggle_favorite(&mut self, id: usize) {
        match self.favorites.iter().position(|f| *f == id) {
            Some(at) => drop(self.favorites.remove(at)),
            None => self.favorites.push(id),
        }
    }

    /// Requête vide = favoris ; sinon préfixe d'abord, puis sous-chaîne.
    pub fn filter(&self, query: &str) -> Vec<usize> {
        self.filter_while(query, || true).unwrap_or_default()
    }

    /// Même filtre, abandonné (`None`) dès que `keep_going` répond non.
    pub fn filter_while(&self, query: &str, keep_going: impl Fn() -> bool) -> Option<Vec<usize>> {
        let q = fold(query.trim());
        if q.is_empty() {
            return Some(self.favorites.clone());
        }
        let (mut prefix, mut inside) = (Vec::new(), Vec::new());
        for (i, e) in self.entries.iter().enumerate() {
            if i % 64 == 0 && !keep_going() {
                return None;
            }
            match e.folded.find(&q) {
                Some(0) => prefix.push(i),
                Some(_) => inside.push(i),
                None => {}
            }
        }
        prefix.extend(inside);
        Some(prefix)
    }
}
