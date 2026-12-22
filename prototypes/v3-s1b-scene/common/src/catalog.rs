use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub description: String,
    pub icon: String,
    folded: String,
}

pub struct Catalog {
    pub entries: Vec<Entry>,
    pub icons: Vec<String>,
    favorites: Vec<usize>,
}

pub fn fold(s: &str) -> String {
    s.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

impl Catalog {
    pub fn load(path: &str) -> std::io::Result<Self> {
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        let entries: Vec<Entry> = json["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                let name = e["name"].as_str().unwrap_or_default().to_string();
                Entry {
                    folded: fold(&name),
                    name,
                    description: e["description"].as_str().unwrap_or_default().to_string(),
                    icon: e["icon"].as_str().unwrap_or_default().to_string(),
                }
            })
            .collect();
        let icons = json["icons"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
        // Favoris de la maquette Launcher 01.
        let favorites = ["Rider", "Firefox", "Azuria", "PowerShell"]
            .iter()
            .filter_map(|n| entries.iter().position(|e| e.name == *n))
            .collect();
        Ok(Self { entries, icons, favorites })
    }

    /// Requête vide = favoris ; sinon préfixe d'abord, puis sous-chaîne, sans casse ni accents.
    pub fn filter(&self, query: &str) -> Vec<usize> {
        let q = fold(query.trim());
        if q.is_empty() {
            return self.favorites.clone();
        }
        let (mut prefix, mut inside) = (Vec::new(), Vec::new());
        for (i, e) in self.entries.iter().enumerate() {
            match e.folded.find(&q) {
                Some(0) => prefix.push(i),
                Some(_) => inside.push(i),
                None => {}
            }
        }
        prefix.extend(inside);
        prefix
    }
}
