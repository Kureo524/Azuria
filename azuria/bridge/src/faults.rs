//! Pannes provoquées par l'autotest du pont (`--bridge-test`), pour éprouver chaque frontière.
//!
//! Absentes du produit : sans la fonctionnalité `selftest`, chaque question rend une constante. Chaque branche de test
//! commence par `BUILT`, sinon un drapeau capturé par une fermeture la laisserait dans l'exécutable (la CI y cherche ses
//! textes). Aucun texte tapé par l'utilisateur ne peut donc déclencher une panne.

/// Les pannes sont-elles compilées ? Faux dans le produit : le compilateur retire alors les branches de test.
pub const BUILT: bool = cfg!(feature = "selftest");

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
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};

    static FAULTS: AtomicU32 = AtomicU32::new(0);
    static DELAY_MS: AtomicU64 = AtomicU64::new(0);
    static ENTRY: Mutex<Option<String>> = Mutex::new(None);
    static ENTRY_ARMED: AtomicBool = AtomicBool::new(false); // évite le verrou à chaque appel de Qt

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

    /// Le prochain appel gardé qui porte ce nom paniquera dès son entrée.
    pub fn arm_entry(entry: &str) {
        *ENTRY.lock().unwrap_or_else(|e| e.into_inner()) = Some(entry.to_owned());
        ENTRY_ARMED.store(true, SeqCst);
    }

    /// Désarme l'entrée et dit si elle l'était encore : l'appel n'est alors pas passé par `guard`.
    pub fn disarm_entry() -> bool {
        ENTRY_ARMED.store(false, SeqCst);
        ENTRY.lock().unwrap_or_else(|e| e.into_inner()).take().is_some()
    }

    pub fn strike(entry: &str) {
        if !ENTRY_ARMED.load(SeqCst) {
            return;
        }
        let hit = ENTRY.lock().unwrap_or_else(|e| e.into_inner()).take_if(|armed| armed == entry).is_some();
        if hit {
            ENTRY_ARMED.store(false, SeqCst);
            panic!("panique provoquée par l'autotest à l'entrée");
        }
    }

    pub fn set_delay_ms(ms: u64) {
        DELAY_MS.store(ms, SeqCst);
    }

    pub fn delay_ms() -> u64 {
        DELAY_MS.load(SeqCst)
    }
}

#[cfg(feature = "selftest")]
pub use armed::{arm, arm_entry, delay_ms, disarm_entry, is_armed, set_delay_ms, strike, take};

/// Appelée par `guard` à chaque entrée : panique si l'autotest l'a demandé pour celle-ci.
#[cfg(not(feature = "selftest"))]
pub fn strike(_: &str) {}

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
