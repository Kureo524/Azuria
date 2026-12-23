//! Travail en arrière-plan pour l'interface : la dernière demande gagne, les autres sont annulées.
//!
//! Un `Pool` appartient à un objet de l'interface et ne l'attend jamais : le détruire rend ses tâches périmées, et ses
//! fils finissent seuls. Au plus `WORKERS` fils par `Pool`, endormis sur leur file quand il n'y a rien à faire (aucune
//! interrogation périodique : rien ne tourne au repos). Les compteurs du processus prouvent qu'aucune tâche ni aucun
//! fil ne reste.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Fils de travail par `Pool` : la borne de concurrence déclarée.
pub const WORKERS: usize = 2;

static SUBMITTED: AtomicUsize = AtomicUsize::new(0);
static FINISHED: AtomicUsize = AtomicUsize::new(0);
static RUNNING: AtomicUsize = AtomicUsize::new(0);
static CANCELLED: AtomicUsize = AtomicUsize::new(0);
static THREADS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static DISORDERED: AtomicUsize = AtomicUsize::new(0);
static INTERRUPTED: AtomicUsize = AtomicUsize::new(0);

/// Compteurs du processus entier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub submitted: usize,
    pub finished: usize,
    pub cancelled: usize,
    pub running: usize,
    /// Fils lancés par `spawn` et pas encore finis.
    pub threads: usize,
    /// Plus grand nombre de tâches vues en même temps.
    pub peak: usize,
    /// Tâches finies après une tâche plus récente du même `Pool`.
    pub disordered: usize,
    /// Tâches commencées puis coupées en plein travail (et pas seulement écartées avant de commencer).
    pub interrupted: usize,
}

pub fn counters() -> Counters {
    Counters {
        submitted: SUBMITTED.load(SeqCst),
        finished: FINISHED.load(SeqCst),
        cancelled: CANCELLED.load(SeqCst),
        running: RUNNING.load(SeqCst),
        threads: THREADS.load(SeqCst),
        peak: PEAK.load(SeqCst),
        disordered: DISORDERED.load(SeqCst),
        interrupted: INTERRUPTED.load(SeqCst),
    }
}

/// Lance un fil compté : `wait_idle` prouve à la sortie qu'aucun ne reste.
pub fn spawn(f: impl FnOnce() + Send + 'static) {
    struct Counted;
    impl Drop for Counted {
        fn drop(&mut self) {
            THREADS.fetch_sub(1, SeqCst);
        }
    }
    THREADS.fetch_add(1, SeqCst);
    let counted = Counted;
    std::thread::spawn(move || {
        let _counted = counted;
        f();
    });
}

/// Attend la fin de tous les fils comptés, `timeout` au plus. Faux s'il en reste un.
pub fn wait_idle(timeout: Duration) -> bool {
    let end = Instant::now() + timeout;
    while THREADS.load(SeqCst) > 0 {
        if Instant::now() > end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    true
}

/// Le texte d'une panique, quel que soit son type.
pub fn panic_text(panic: &(dyn Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panique sans message".into())
}

/// Une demande est périmée dès qu'une plus récente est soumise, qu'elle est annulée, ou que son `Pool` est détruit.
#[derive(Clone, Debug)]
pub struct Token {
    generation: u64,
    current: Arc<AtomicU64>,
}

impl Token {
    pub fn is_stale(&self) -> bool {
        self.current.load(SeqCst) != self.generation
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// Ce que la tâche a donné : une valeur, ou le texte d'une panique rattrapée dans le fil de travail.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    Done(T),
    Panicked(String),
}

type Job = Box<dyn FnOnce() + Send>;

pub struct Pool {
    jobs: mpsc::Sender<Job>,
    current: Arc<AtomicU64>,
    latest_done: Arc<AtomicU64>,
}

impl Default for Pool {
    fn default() -> Self {
        let (jobs, queue) = mpsc::channel::<Job>();
        let queue = Arc::new(Mutex::new(queue));
        for _ in 0..WORKERS {
            let queue = queue.clone();
            spawn(move || {
                loop {
                    // Le verrou est rendu avant d'exécuter la tâche : deux tâches tournent vraiment en parallèle.
                    let job = queue.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok(job) = job else { break }; // le `Pool` est détruit : le fil s'arrête
                    PEAK.fetch_max(RUNNING.fetch_add(1, SeqCst) + 1, SeqCst);
                    job();
                    RUNNING.fetch_sub(1, SeqCst);
                    FINISHED.fetch_add(1, SeqCst);
                }
            });
        }
        Self { jobs, current: Arc::default(), latest_done: Arc::default() }
    }
}

impl Pool {
    /// Rend périmé tout ce qui a été soumis, sans rien soumettre.
    pub fn cancel(&self) {
        self.current.fetch_add(1, SeqCst);
    }

    /// Soumet une tâche et rend sa génération. `work` tourne dans un fil de travail et consulte le jeton pour s'arrêter
    /// tôt (`None` = abandonnée). `publish` reçoit le jeton et le résultat, dans le fil de travail : l'appelant le
    /// revérifie dans son propre fil, juste avant d'appliquer le résultat. Une tâche périmée n'est jamais publiée.
    pub fn submit<T: 'static>(
        &self,
        work: impl FnOnce(&Token) -> Option<T> + Send + 'static,
        publish: impl FnOnce(Token, Outcome<T>) + Send + 'static,
    ) -> u64 {
        let generation = self.current.fetch_add(1, SeqCst) + 1;
        let token = Token { generation, current: self.current.clone() };
        SUBMITTED.fetch_add(1, SeqCst);
        let latest_done = self.latest_done.clone();
        let job: Job = Box::new(move || {
            let started = !token.is_stale();
            let result = catch_unwind(AssertUnwindSafe(|| if started { work(&token) } else { None }));
            if started && latest_done.fetch_max(generation, SeqCst) > generation {
                DISORDERED.fetch_add(1, SeqCst);
            }
            let outcome = match result {
                Ok(Some(value)) if !token.is_stale() => Outcome::Done(value),
                Err(panic) if !token.is_stale() => Outcome::Panicked(panic_text(&*panic)),
                stale => {
                    if started && matches!(stale, Ok(None)) {
                        INTERRUPTED.fetch_add(1, SeqCst);
                    }
                    CANCELLED.fetch_add(1, SeqCst);
                    return;
                }
            };
            // Une panique de `publish` ne doit pas tuer le fil de travail.
            let _ = catch_unwind(AssertUnwindSafe(|| publish(token, outcome)));
        });
        // L'envoi n'échoue que si tous les fils sont morts ; ils ne sortent qu'à la destruction du `Pool`.
        let _ = self.jobs.send(job);
        generation
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.cancel();
    }
}
