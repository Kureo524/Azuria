//! Jetons du design system (DS-01) : lecture et règles de la charte.
//!
//! Les jetons sont la seule source des couleurs, rayons, espacements, tailles et durées de l'interface
//! (`ui/tokens.json`). Ce module les lit et vérifie les règles chiffrées de la charte (`DESIGN_SYSTEM.md`) : contrastes,
//! grille de 4 DIP, tailles des cibles. Une retouche qui sort d'une règle doit être un choix, pas un oubli : la CI échoue.

use crate::health::Report;
use serde_json::Value;

/// Chemins que l'interface lit. Un fichier qui en perd un est refusé avant d'atteindre QML.
const REQUIRED: &[&str] = &[
    "color.surface.obsidian",
    "color.text.primary",
    "color.text.secondary",
    "color.text.tertiary",
    "color.text.disabled",
    "color.text.secondaryOnSelected",
    "color.accent.primary",
    "color.accent.iris",
    "color.accent.mist",
    "color.accent.silver",
    "color.semantic.danger",
    "color.semantic.dangerOnSelected",
    "color.state.hover",
    "color.state.pressed",
    "color.state.selected",
    "color.state.source",
    "color.state.focus",
    "role.frame",
    "role.panel",
    "role.floating",
    "role.iconTileOpacity",
    "stroke.hairline",
    "stroke.width",
    "shadow.color",
    "shadow.opacity",
    "shadow.blur",
    "shadow.offset",
    "space.1",
    "space.2",
    "space.3",
    "space.4",
    "space.6",
    "space.12",
    "radius.detail",
    "radius.control",
    "radius.panel",
    "radius.window",
    "radius.fillet",
    "frame.thickness",
    "type.family",
    "type.panelTitle.size",
    "type.entryTitle.size",
    "type.body.size",
    "type.description.size",
    "type.heading.size",
    "type.secondary.size",
    "control.entryHeight",
    "control.entryIcon",
    "control.iconTextGap",
    "control.entryGap",
    "control.actionHeight",
    "control.actionGap",
    "control.actionIcon",
    "control.searchHeight",
    "control.searchIcon",
    "control.minHit",
    "layout.launcherWidth",
    "layout.satelliteWidth",
    "layout.satelliteGap",
    "layout.satelliteMargin",
    "layout.satellitePadding",
    "layout.panelInset",
    "layout.slotInset",
    "layout.visibleRows",
    "motionMs.hover",
    "motion.panelStiffness",
    "motion.satelliteStiffness",
    "motion.reduced",
];

/// Couleurs hors du bloc `color`.
const OTHER_COLOURS: &[&str] = &["role.frame", "role.panel", "role.floating", "stroke.hairline", "shadow.color"];

/// Paires texte / fond à tenir au contraste demandé (WCAG 2) : 4,5:1 pour du texte, 3:1 pour un filet de focus.
const CONTRASTS: &[(&str, &str, &str, f64)] = &[
    ("texte principal / panneau", "color.text.primary", "role.panel", 4.5),
    ("texte secondaire / panneau", "color.text.secondary", "role.panel", 4.5),
    ("texte secondaire / sélection", "color.text.secondaryOnSelected", "color.state.selected", 4.5),
    ("texte secondaire / survol", "color.text.secondary", "color.state.hover", 4.5),
    ("texte secondaire / satellite", "color.text.secondary", "role.floating", 4.5),
    ("texte secondaire / source du satellite", "color.text.secondary", "color.state.source", 4.5),
    ("action sensible / sélection", "color.semantic.dangerOnSelected", "color.state.selected", 4.5),
    ("action sensible / satellite", "color.semantic.danger", "role.floating", 4.5),
    ("filet de sélection / panneau", "color.state.focusRing", "role.panel", 3.0),
    ("filet de sélection / fond sélectionné", "color.state.focusRing", "color.state.selected", 3.0),
];

/// Longueurs qui doivent tomber sur la grille de 4 DIP.
const GRID: &[&str] = &[
    "control.entryHeight",
    "control.entryIcon",
    "control.iconTextGap",
    "control.entryGap",
    "control.actionHeight",
    "control.searchHeight",
    "layout.launcherWidth",
    "layout.satelliteWidth",
    "layout.satelliteGap",
    "layout.panelInset",
    "layout.slotInset",
];

/// Jetons lus et complets. Le texte d'origine est gardé : c'est lui que l'interface reçoit.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    text: String,
    value: Value,
}

impl Tokens {
    /// Lit des jetons. Refuse un JSON invalide, un schéma inconnu ou un chemin manquant, avec un message en clair.
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| format!("JSON invalide : {e}"))?;
        match value.get("schemaVersion").and_then(Value::as_u64) {
            Some(1) => {}
            other => return Err(format!("schemaVersion 1 attendu, trouvé {other:?}")),
        }
        let missing: Vec<&str> = REQUIRED.iter().copied().filter(|p| lookup(&value, p).is_none()).collect();
        if !missing.is_empty() {
            return Err(format!("jetons manquants : {}", missing.join(", ")));
        }
        Ok(Self { text: text.to_owned(), value })
    }

    /// Le texte JSON, tel que lu.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Valeur d'un chemin pointé (`control.entryHeight`).
    pub fn get(&self, path: &str) -> Option<&Value> {
        lookup(&self.value, path)
    }

    fn number(&self, path: &str) -> Option<f64> {
        self.get(path).and_then(Value::as_f64)
    }

    fn color(&self, path: &str) -> Option<Rgb> {
        self.get(path).and_then(Value::as_str).and_then(Rgb::parse)
    }

    /// Règles chiffrées de la charte, ajoutées au rapport.
    pub fn check_rules(&self, report: &mut Report) {
        for &(name, text, background, min) in CONTRASTS {
            let (detail, ok) = match (self.color(text), self.color(background)) {
                (Some(a), Some(b)) => {
                    let ratio = contrast(a, b);
                    (format!("{ratio:.2} ≥ {min}"), ratio >= min)
                }
                _ => (format!("couleur illisible : {text} ou {background}"), false),
            };
            report.check(format!("contraste {name}"), ok, detail);
        }

        let off: Vec<String> = GRID
            .iter()
            .filter_map(|&p| match self.number(p) {
                Some(v) if v % 4.0 == 0.0 => None,
                v => Some(format!("{p} = {v:?}")),
            })
            .collect();
        report.check("grille de 4 DIP", off.is_empty(), off.join(", "));

        let hit = self.number("control.minHit").unwrap_or(f64::INFINITY);
        let smallest = ["control.entryHeight", "control.actionHeight", "control.searchHeight"]
            .iter()
            .map(|p| self.number(p).unwrap_or(0.0))
            .fold(f64::INFINITY, f64::min);
        report.check(
            "zones cliquables d'au moins 32 DIP",
            hit >= 32.0 && smallest >= hit,
            format!("cible minimale {hit}, plus petit contrôle {smallest}"),
        );

        let gap = self.number("control.entryGap").unwrap_or(f64::NAN);
        report.check("4 DIP au plus entre résultats", gap <= 4.0, format!("{gap}"));
        let icon = self.number("control.entryIcon").unwrap_or(f64::NAN);
        report.check("icône de résultat de 28 à 32 DIP", (28.0..=32.0).contains(&icon), format!("{icon}"));

        let unreadable: Vec<&str> = REQUIRED
            .iter()
            .copied()
            .filter(|p| p.starts_with("color.") || OTHER_COLOURS.contains(p))
            .filter(|p| self.color(p).is_none())
            .collect();
        report.check("couleurs au format #RRGGBB", unreadable.is_empty(), unreadable.join(", "));
    }
}

fn lookup<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, key| v.get(key))
}

/// Couleur opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Lit `#RRGGBB`.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Self(byte(0)?, byte(2)?, byte(4)?))
    }

    /// Luminance relative (WCAG 2).
    pub fn luminance(self) -> f64 {
        let channel = |c: u8| {
            let v = f64::from(c) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(self.0) + 0.7152 * channel(self.1) + 0.0722 * channel(self.2)
    }
}

/// Rapport de contraste WCAG 2 entre deux couleurs opaques, de 1 à 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
