//! Travail en arrière-plan : la dernière demande gagne, les autres sont annulées. Au plus `WORKERS` fils par `Pool`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};

pub const WORKERS: usize = 2;

static SUBMITTED: AtomicUsize = AtomicUsize::new(0);
static FINISHED: AtomicUsize = AtomicUsize::new(0);
static RUNNING: AtomicUsize = AtomicUsize::new(0);
static CANCELLED: AtomicUsize = AtomicUsize::new(0);
static THREADS: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static DISORDERED: AtomicUsize = AtomicUsize::new(0);
static INTERRUPTED: AtomicUsize = AtomicUsize::new(0);

/// Fil compté : `wait_idle` prouve à la sortie qu'aucun ne reste.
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

/// Attend la fin de tous les fils comptés. Faux s'il en reste un.
pub fn wait_idle(timeout: std::time::Duration) -> bool {
    let end = std::time::Instant::now() + timeout;
    while THREADS.load(SeqCst) > 0 {
        if std::time::Instant::now() > end {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    true
}

/// Compteurs du processus entier, pour prouver qu'aucune tâche ni aucun fil ne reste.
#[derive(Clone, Copy, Debug)]
pub struct Counters {
    pub submitted: usize,
    pub finished: usize,
    pub cancelled: usize,
    pub running: usize,
    pub threads: usize,
    /// Plus grand nombre de tâches vues en même temps.
    pub peak: usize,
    /// Tâches réellement finies après une tâche plus récente du même `Pool`.
    pub disordered: usize,
    /// Tâches commencées puis coupées en cours de travail (et pas seulement écartées avant de commencer).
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

/// Une demande est périmée dès qu'une plus récente est soumise, ou que le `Pool` est détruit.
#[derive(Clone)]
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

pub enum Outcome<T> {
    Done(T),
    Panicked(String),
}

type Job = Box<dyn FnOnce() + Send>;

/// Détruire un `Pool` n'attend personne (il appartient au fil de l'interface) : ses tâches deviennent périmées, ses fils
/// finissent seuls. `wait_idle` les attend une seule fois, à la sortie du programme.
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
                    let Ok(job) = job else { break };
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
    /// Annule tout ce qui précède, sans rien soumettre.
    pub fn cancel(&self) {
        self.current.fetch_add(1, SeqCst);
    }

    /// `work` tourne dans un fil de travail et consulte le jeton pour s'arrêter tôt (`None` = abandonné). `publish`
    /// reçoit le jeton : l'appelant le revérifie dans son propre fil, juste avant d'appliquer le résultat.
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
                Ok(value) => {
                    if started && value.is_none() {
                        INTERRUPTED.fetch_add(1, SeqCst);
                    }
                    CANCELLED.fetch_add(1, SeqCst);
                    return;
                }
                Err(panic) => Outcome::Panicked(panic_text(&*panic)),
            };
            // Une panique de `publish` ne doit pas tuer le fil de travail.
            let _ = catch_unwind(AssertUnwindSafe(|| publish(token, outcome)));
        });
        // L'envoi ne peut échouer que si tous les fils sont morts ; ils ne sortent qu'à la destruction.
        let _ = self.jobs.send(job);
        generation
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub fn panic_text(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panique sans message".into())
}
