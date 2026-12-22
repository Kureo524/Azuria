//! Rapport de contrôle : une suite de vérifications nommées, réussies ou non, écrite en JSON.
//!
//! Sert à l'autotest du programme livré (`azuria.exe --selftest sortie.json`) : la CI le lance sur une autre machine
//! et lit ce rapport, au lieu de croire un simple code de sortie.

use serde_json::{Value, json};

/// Une vérification et son résultat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    /// Ce qui a été observé, pour comprendre un échec sans relancer.
    pub detail: String,
}

/// Une suite de vérifications. Le rapport est réussi seulement s'il en contient au moins une et qu'aucune n'échoue.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    checks: Vec<Check>,
}

impl Report {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute une vérification.
    pub fn check(&mut self, name: impl Into<String>, ok: bool, detail: impl Into<String>) -> &mut Self {
        self.checks.push(Check { name: name.into(), ok, detail: detail.into() });
        self
    }

    /// Ajoute une vérification d'égalité, avec les deux valeurs dans le détail.
    pub fn equal(&mut self, name: impl Into<String>, expected: &str, observed: &str) -> &mut Self {
        let detail = format!("attendu « {expected} », observé « {observed} »");
        self.check(name, expected == observed, detail)
    }

    pub fn checks(&self) -> &[Check] {
        &self.checks
    }

    /// Vrai si au moins une vérification a été faite et qu'aucune n'a échoué. Un rapport vide n'est pas un succès.
    pub fn passed(&self) -> bool {
        !self.checks.is_empty() && self.checks.iter().all(|c| c.ok)
    }

    /// Le rapport en JSON : `{"passed": bool, "version": "...", "checks": [{"name", "ok", "detail"}]}`.
    pub fn to_json(&self) -> String {
        let checks: Vec<Value> =
            self.checks.iter().map(|c| json!({"name": c.name, "ok": c.ok, "detail": c.detail})).collect();
        let value = json!({"passed": self.passed(), "version": crate::version(), "checks": checks});
        serde_json::to_string_pretty(&value).expect("un Value se sérialise toujours")
    }
}
