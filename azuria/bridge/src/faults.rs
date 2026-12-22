//! Pannes provoquées par l'autotest du pont (`--bridge-test`), pour éprouver chaque frontière.
//!
//! Absentes du produit : sans la fonctionnalité `selftest`, chaque question rend une constante et le compilateur retire
//! les branches de test. Aucun texte tapé par l'utilisateur ne peut donc déclencher une panne.

/// Une panne, armée par la sonde de l'autotest et lue au moment où la commande ou la tâche part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "selftest"), allow(dead_code))]
pub enum Fault {
    /// La prochaine écriture de `query` panique au milieu, après avoir annulé la recherche en cours.
    PanicInCommand = 1,
    /// La prochaine tâche de fond panique dans son fil de travail.
    PanicInTask = 2,
    /// Le résultat de la prochaine tâche panique à sa réception, dans le fil de Qt.
    PanicOnReceive = 4,
    /// La prochaine tâche attend un peu avant de se mettre dans la file : l'objet peut être détruit juste avant.
    HoldBeforeQueue = 8,
    /// La prochaine tâche se met dans la file sans s'arrêter : l'objet est détruit pendant une mise en file.
    Storm = 16,
    /// Tant qu'elle est armée, les tâches ignorent l'annulation : elles finissent vraiment dans le désordre.
    Stubborn = 32,
}

#[cfg(feature = "selftest")]
mod armed {
    use super::Fault;
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

    static FAULTS: AtomicU32 = AtomicU32::new(0);
    static DELAY_MS: AtomicU64 = AtomicU64::new(0);

    pub fn arm(fault: Fault, on: bool) {
        if on {
            FAULTS.fetch_or(fault as u32, SeqCst);
        } else {
            FAULTS.fetch_and(!(fault as u32), SeqCst);
        }
    }

    pub fn take(fault: Fault) -> bool {
        FAULTS.fetch_and(!(fault as u32), SeqCst) & fault as u32 != 0
    }

    pub fn is_armed(fault: Fault) -> bool {
        FAULTS.load(SeqCst) & fault as u32 != 0
    }

    pub fn set_delay_ms(ms: u64) {
        DELAY_MS.store(ms, SeqCst);
    }

    pub fn delay_ms() -> u64 {
        DELAY_MS.load(SeqCst)
    }
}

#[cfg(feature = "selftest")]
pub use armed::{arm, delay_ms, is_armed, set_delay_ms, take};

/// Désarme la panne et dit si elle était armée (une seule fois).
#[cfg(not(feature = "selftest"))]
pub fn take(_: Fault) -> bool {
    false
}

/// La panne est-elle armée ? (sans la désarmer)
#[cfg(not(feature = "selftest"))]
pub fn is_armed(_: Fault) -> bool {
    false
}

/// Travail simulé ajouté à chaque tâche de fond, en millisecondes.
#[cfg(not(feature = "selftest"))]
pub fn delay_ms() -> u64 {
    0
}
