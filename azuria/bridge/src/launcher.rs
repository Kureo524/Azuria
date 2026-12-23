//! `LauncherModel` : le catalogue du launcher vu par le QML, un `QAbstractListModel` au-dessus du cœur.
//!
//! Le pont ne décide rien (ADR-0001, §4) : le filtre, la sélection et les étapes d'une transition viennent du cœur
//! (`catalog`, `results`, `tasks`). Ici, on traduit, avec deux règles :
//! - **tout** ce que Qt appelle passe par `guard` (`command` pour ce qui modifie) ;
//! - **l'état d'abord, les signaux ensuite** : tout ce qui peut échouer est calculé avant la première modification, et
//!   entre un `begin…Rows` et son `end…Rows` il n'y a qu'une affectation.
//!
//! Recherche asynchrone : la dernière demande gagne. Un résultat est revérifié dans le fil de Qt juste avant d'être
//! appliqué ; un résultat périmé, ou destiné à un objet détruit, est jeté sans être appliqué.

use crate::faults::{self, Fault};
use crate::guard::guard;
use azuria_core::catalog::{Catalog, CatalogError};
use azuria_core::listdiff::Change;
use azuria_core::results::Results;
use azuria_core::tasks::{Outcome, Pool, Token};
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant, QModelIndex, QString, QVariant,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: types de cxx-qt-lib, aux signatures vérifiées par le compilateur C++.
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }
    // SAFETY: QAbstractListModel ne sert que de classe de base, dans le fil de Qt.
    unsafe extern "C++Qt" {
        include!(<QtCore/QAbstractListModel>);
        #[qobject]
        type QAbstractListModel;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, query, READ, WRITE = set_query, NOTIFY)]
        #[qproperty(i32, count, READ, NOTIFY)]
        #[qproperty(i32, selected_row, cxx_name = "selectedRow", READ, NOTIFY)]
        #[qproperty(bool, busy, READ, NOTIFY)]
        #[qproperty(QString, error_text, cxx_name = "errorText", READ, NOTIFY)]
        type LauncherModel = super::LauncherModelRust;

        #[cxx_name = "setQuery"]
        fn set_query(self: Pin<&mut LauncherModel>, query: QString);
        /// Les rôles d'une ligne, par nom ; vide si la ligne n'existe pas.
        #[qinvokable]
        fn get(self: &LauncherModel, row: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        fn select(self: Pin<&mut LauncherModel>, row: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "toggleFavorite"]
        fn toggle_favorite(self: Pin<&mut LauncherModel>, row: i32) -> bool;
        /// Filtre dans un fil de travail ; la dernière demande gagne. Rend sa génération (0 si elle n'est pas partie).
        #[qinvokable]
        fn search(self: Pin<&mut LauncherModel>, query: &QString) -> i32;
        /// Émis dans le fil de Qt à chaque résultat de recherche appliqué, avec sa génération.
        #[qsignal]
        fn published(self: Pin<&mut LauncherModel>, generation: i32);

        #[qinvokable]
        #[cxx_override]
        fn data(self: &LauncherModel, index: &QModelIndex, role: i32) -> QVariant;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &LauncherModel, parent: &QModelIndex) -> i32;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &LauncherModel) -> QHash_i32_QByteArray;

        /// # Safety
        /// Toujours suivi de `end_insert_rows` ; seul `apply` l'appelle.
        #[inherit]
        #[cxx_name = "beginInsertRows"]
        unsafe fn begin_insert_rows(self: Pin<&mut LauncherModel>, parent: &QModelIndex, first: i32, last: i32);
        /// # Safety
        /// Toujours précédé de `begin_insert_rows`.
        #[inherit]
        #[cxx_name = "endInsertRows"]
        unsafe fn end_insert_rows(self: Pin<&mut LauncherModel>);
        /// # Safety
        /// Toujours suivi de `end_remove_rows` ; seul `apply` l'appelle.
        #[inherit]
        #[cxx_name = "beginRemoveRows"]
        unsafe fn begin_remove_rows(self: Pin<&mut LauncherModel>, parent: &QModelIndex, first: i32, last: i32);
        /// # Safety
        /// Toujours précédé de `begin_remove_rows`.
        #[inherit]
        #[cxx_name = "endRemoveRows"]
        unsafe fn end_remove_rows(self: Pin<&mut LauncherModel>);
    }

    // SAFETY: signal et méthode hérités, sans autre précondition que le fil de Qt, garanti par `Pin<&mut Self>`.
    unsafe extern "RustQt" {
        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut LauncherModel>, from: &QModelIndex, to: &QModelIndex, roles: &QList_i32);
        #[inherit]
        fn index(self: &LauncherModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
    }

    impl cxx_qt::Threading for LauncherModel {}
    impl UniquePtr<LauncherModel> {}

    #[namespace = "rust::cxxqtlib1"]
    // SAFETY: `make_unique` rend un objet neuf, possédé par l'appelant.
    unsafe extern "C++" {
        include!("cxx-qt-lib/common.h");
        #[rust_name = "new_launcher_model"]
        fn make_unique() -> UniquePtr<LauncherModel>;
    }
}

cxx_qt::impl_transitive_cast!(qobject::LauncherModel, qobject::QAbstractListModel, cxx_qt::QObject);

pub(crate) const NAME: i32 = 257; // Qt::UserRole + 1
const DESCRIPTION: i32 = 258;
const ICON: i32 = 259;
const KIND: i32 = 260;
const FAVORITE: i32 = 261;
const ROLES: [(i32, &str); 5] =
    [(NAME, "name"), (DESCRIPTION, "description"), (ICON, "icon"), (KIND, "kind"), (FAVORITE, "favorite")];

/// Erreur de repos d'un modèle sans catalogue : un succès ne l'efface pas.
const NO_CATALOG: &str = "aucun catalogue installé";

static CATALOG: OnceLock<Arc<Catalog>> = OnceLock::new();

/// Installe le catalogue lu par tous les modèles. À appeler avant d'en créer ; un second appel est ignoré (faux).
pub fn install_catalog(catalog: Catalog) -> bool {
    CATALOG.set(Arc::new(catalog)).is_ok()
}

static QT_THREAD: OnceLock<ThreadId> = OnceLock::new();
static CREATED: AtomicUsize = AtomicUsize::new(0);
static DESTROYED: AtomicUsize = AtomicUsize::new(0);
static WRONG_THREAD: AtomicUsize = AtomicUsize::new(0);
static DELIVERED: AtomicUsize = AtomicUsize::new(0); // résultats mis dans la file d'un objet vivant
static ORPHANS: AtomicUsize = AtomicUsize::new(0); // résultats arrivés après la destruction de l'objet
static CROSSED: AtomicUsize = AtomicUsize::new(0); // rafales de mise en file coupées par la destruction (autotest)
/// Autotest : publications arrêtées juste avant leur mise en file (`Fault::HoldBeforeQueue`).
pub(crate) static HOLDING: AtomicUsize = AtomicUsize::new(0);
/// Autotest : mises en file acceptées par la rafale en cours (`Fault::Storm`).
pub(crate) static STORM: AtomicUsize = AtomicUsize::new(0);
/// Autotest : la destruction arrive, la rafale en cours ne doit plus dormir entre deux appels.
pub(crate) static STRIKING: AtomicBool = AtomicBool::new(false);
/// Autotest : plus longue rafale.
pub(crate) static LONGEST_STORM: AtomicUsize = AtomicUsize::new(0);
/// Autotest : entrée et sortie des derniers appels de mise en file de la rafale, pour les comparer à la destruction.
pub(crate) static LAST_CALLS: Mutex<Vec<(Instant, Instant)>> = Mutex::new(Vec::new());

/// Cycle de vie des modèles, pour l'autotest : créés, détruits, accès hors du fil de Qt, résultats livrés, résultats
/// orphelins, rafales coupées par la destruction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lifetimes {
    pub created: usize,
    pub destroyed: usize,
    pub wrong_thread: usize,
    pub delivered: usize,
    pub orphans: usize,
    pub crossed: usize,
}

pub fn lifetimes() -> Lifetimes {
    Lifetimes {
        created: CREATED.load(SeqCst),
        destroyed: DESTROYED.load(SeqCst),
        wrong_thread: WRONG_THREAD.load(SeqCst),
        delivered: DELIVERED.load(SeqCst),
        orphans: ORPHANS.load(SeqCst),
        crossed: CROSSED.load(SeqCst),
    }
}

fn on_qt_thread() -> bool {
    QT_THREAD.get() == Some(&std::thread::current().id())
}

pub struct LauncherModelRust {
    query: QString,
    pub(crate) count: i32,
    selected_row: i32,
    busy: bool,
    pub(crate) error_text: QString,
    /// Erreurs affichées depuis la création : un succès n'efface pas celle qu'un gestionnaire QML vient de provoquer.
    errors: u64,
    catalog: Option<Arc<Catalog>>,
    results: Results,
    /// Numéro de la dernière commande `query` ou `search` reçue, même différée : une plus récente l'emporte toujours.
    commands: u64,
    /// Résultats de ce modèle mis dans la file de Qt (autotest).
    pub(crate) delivered: Arc<AtomicUsize>,
    /// Des lignes sont en train de changer : toute autre modification attend son tour dans la file.
    applying: bool,
    /// Créé à la première recherche : un modèle qui ne cherche pas ne lance aucun fil.
    pool: Option<Pool>,
}

impl Drop for LauncherModelRust {
    fn drop(&mut self) {
        DESTROYED.fetch_add(1, SeqCst);
        if !on_qt_thread() {
            WRONG_THREAD.fetch_add(1, SeqCst);
        }
    }
}

impl Default for LauncherModelRust {
    fn default() -> Self {
        CREATED.fetch_add(1, SeqCst);
        let initial = guard("LauncherModel (création)", || {
            QT_THREAD.get_or_init(|| std::thread::current().id()); // le premier modèle naît dans le fil de Qt
            let catalog = CATALOG.get().cloned();
            let results = Results::new(catalog.as_ref().map(|c| c.filter("")).unwrap_or_default());
            (catalog, results)
        });
        let (error, (catalog, results)) = match initial {
            Ok((None, results)) => (NO_CATALOG.to_owned(), (None, results)),
            Ok(state) => (String::new(), state),
            Err(text) => (text, (None, Results::default())),
        };
        Self {
            query: QString::default(),
            count: results.rows().len() as i32,
            selected_row: results.selected().map_or(-1, |r| r as i32),
            busy: false,
            error_text: QString::from(error.as_str()),
            errors: 0,
            catalog,
            results,
            commands: 0,
            delivered: Arc::default(),
            applying: false,
            pool: None,
        }
    }
}

impl qobject::LauncherModel {
    /// Enferme une commande entière. Une panique devient `errorText` ; les lignes et la requête restent celles d'avant.
    fn command<T: Default>(mut self: Pin<&mut Self>, entry: &str, f: impl FnOnce(Pin<&mut Self>) -> T) -> T {
        if !on_qt_thread() {
            WRONG_THREAD.fetch_add(1, SeqCst); // toute modification passe ici : l'affinité est vérifiée à chaque fois
        }
        match guard(entry, || f(self.as_mut())) {
            Ok(value) => value,
            Err(text) => {
                let _ = guard(entry, || self.set_error(&text));
                T::default()
            }
        }
    }

    /// Un signal de lignes peut rappeler le modèle (QML réentrant). Changer les lignes à ce moment corromprait la
    /// transition en cours : la commande est remise dans la file de Qt et passe juste après. Rend vrai si la commande ne
    /// doit pas s'exécuter maintenant, même quand la file la refuse (l'objet est en train d'être détruit).
    fn postpone(self: Pin<&mut Self>, f: impl FnOnce(Pin<&mut Self>) + Send + 'static) -> bool {
        if !self.applying {
            return false;
        }
        let _ = self.qt_thread().queue(move |model| {
            model.command("LauncherModel (commande différée)", |m| {
                if m.applying {
                    // Boucle d'événements ouverte dans un gestionnaire : on abandonne, sans se remettre en file sans fin.
                    m.set_error("commande abandonnée : les lignes changent encore");
                } else {
                    f(m);
                }
            });
        });
        true
    }

    /// Le rang d'une commande se prend à sa réception : différée, elle ne passe pas devant une plus récente.
    fn next_command(mut self: Pin<&mut Self>) -> u64 {
        self.as_mut().rust_mut().commands += 1;
        self.commands
    }

    pub fn set_query(self: Pin<&mut Self>, query: QString) {
        self.command("LauncherModel.query", |mut this| {
            let (mine, errors) = (this.as_mut().next_command(), this.errors);
            // Tout de suite, même si la commande est différée : le résultat d'une recherche peut attendre devant elle dans
            // la file de Qt. Et même si la requête affichée est déjà la bonne.
            this.as_mut().invalidate();
            let later = query.to_string();
            if !this.as_mut().postpone(move |m| m.filter(mine, errors, QString::from(later.as_str()))) {
                this.filter(mine, errors, query);
            }
        });
    }

    fn filter(mut self: Pin<&mut Self>, mine: u64, errors: u64, query: QString) {
        // Autotest : une panique au milieu d'une commande, après un premier effet (la recherche annulée).
        if faults::BUILT && faults::take(Fault::PanicInCommand) {
            panic!("panique provoquée par l'autotest");
        }
        // Une commande plus récente gagne : lancée par un gestionnaire de `busyChanged`, ou passée devant celle-ci
        // pendant qu'elle était différée.
        if self.commands != mine {
            return;
        }
        if self.query != query {
            let rows = self.catalog.as_ref().map(|c| c.filter(&query.to_string())).unwrap_or_default();
            self.as_mut().show(query, &rows);
        }
        self.clear_error(errors);
    }

    fn invalidate(mut self: Pin<&mut Self>) {
        if let Some(pool) = &self.pool {
            pool.cancel();
        }
        self.as_mut().set_busy(false);
    }

    /// Affiche un résultat. Les étapes sont calculées avant la première modification.
    fn show(mut self: Pin<&mut Self>, query: QString, rows: &[usize]) {
        let steps = self.results.transition(rows);
        let changed = self.query != query;
        self.as_mut().rust_mut().query = query;
        self.as_mut().apply(steps);
        if changed {
            self.query_changed();
        }
    }

    /// Seul endroit qui change les lignes.
    fn apply(mut self: Pin<&mut Self>, steps: Vec<(Change, Results)>) {
        self.as_mut().rust_mut().applying = true;
        let root = QModelIndex::default();
        for (change, next) in steps {
            // SAFETY: chaque `begin` est suivi de son `end`, dans le fil de Qt, avec une seule affectation entre les
            // deux : rien qui puisse paniquer, et aucune autre modification possible (`applying`).
            unsafe {
                match change {
                    Change::Remove { first, last } => {
                        self.as_mut().begin_remove_rows(&root, first as i32, last as i32);
                        self.as_mut().rust_mut().results = next;
                        self.as_mut().end_remove_rows();
                    }
                    Change::Insert { first, ids } => {
                        let last = first + ids.len() - 1;
                        self.as_mut().begin_insert_rows(&root, first as i32, last as i32);
                        self.as_mut().rust_mut().results = next;
                        self.as_mut().end_insert_rows();
                    }
                }
            }
        }
        self.as_mut().rust_mut().applying = false;
        let count = self.results.rows().len() as i32;
        if count != self.count {
            self.as_mut().rust_mut().count = count;
            self.as_mut().count_changed();
        }
        self.sync_selection();
    }

    fn sync_selection(mut self: Pin<&mut Self>) {
        let row = self.results.selected().map_or(-1, |r| r as i32);
        if row != self.selected_row {
            self.as_mut().rust_mut().selected_row = row;
            self.selected_row_changed();
        }
    }

    fn set_busy(mut self: Pin<&mut Self>, busy: bool) {
        if self.busy != busy {
            self.as_mut().rust_mut().busy = busy;
            self.busy_changed();
        }
    }

    /// Dernière erreur, visible dans l'interface ; vide quand tout va bien.
    fn set_error(mut self: Pin<&mut Self>, text: &str) {
        self.as_mut().rust_mut().errors += u64::from(!text.is_empty());
        if self.error_text.to_string() != text {
            self.as_mut().rust_mut().error_text = QString::from(text);
            self.error_text_changed();
        }
    }

    /// Après un succès : efface l'erreur, sauf si une autre est apparue depuis `errors`, relevé au début de la commande.
    fn clear_error(self: Pin<&mut Self>, errors: u64) {
        if self.errors == errors {
            let rest = if self.catalog.is_some() { "" } else { NO_CATALOG };
            self.set_error(rest);
        }
    }

    pub fn select(self: Pin<&mut Self>, row: i32) -> bool {
        self.command("LauncherModel.select", |mut this| {
            let done =
                !this.applying && usize::try_from(row).is_ok_and(|row| this.as_mut().rust_mut().results.select(row));
            this.sync_selection();
            done
        })
    }

    pub fn search(self: Pin<&mut Self>, query: &QString) -> i32 {
        self.command("LauncherModel.search", |mut this| {
            // Rien à différer : les lignes ne changeront qu'à la réception, plus tard dans la file de Qt.
            this.as_mut().next_command();
            let text = query.to_string();
            // Les pannes et le travail simulé sont lus ici, au départ : chaque demande garde les siens.
            let (panic_in_task, panic_on_receive) =
                (faults::take(Fault::PanicInTask), faults::take(Fault::PanicOnReceive));
            let (hold, storm, stubborn) =
                (faults::take(Fault::HoldBeforeQueue), faults::take(Fault::Storm), faults::is_armed(Fault::Stubborn));
            let delay = Duration::from_millis(faults::delay_ms());
            let qt = this.qt_thread();
            let delivered = this.delivered.clone();
            let asked = this.catalog.clone();
            let catalog = asked.clone();
            let work = move |token: &Token| {
                if faults::BUILT && panic_in_task {
                    panic!("panique provoquée par l'autotest");
                }
                let until = Instant::now() + delay;
                while Instant::now() < until {
                    if token.is_stale() && !stubborn {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                let rows = match catalog {
                    Some(c) if stubborn => c.filter(&text),
                    Some(c) => c.filter_while(&text, || !token.is_stale())?,
                    None => Vec::new(),
                };
                Some((text, rows))
            };
            let publish = move |token: Token, outcome: Outcome<(String, Vec<usize>)>| {
                if faults::BUILT && hold {
                    HOLDING.fetch_add(1, SeqCst);
                    // Le jeton périme quand l'état Rust est détruit, après la fermeture de la file : pas de délai à deviner.
                    let limit = Instant::now() + Duration::from_secs(1);
                    while !token.is_stale() && Instant::now() < limit {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                }
                if faults::BUILT && storm {
                    flood(&qt);
                    return;
                }
                // Une erreur de mise en file veut dire que l'objet Qt est détruit : le résultat n'intéresse personne.
                let queued = qt.queue(move |mut model| {
                    let mine = token.clone();
                    let done = model.as_mut().command("LauncherModel (résultat)", |m| {
                        m.receive(token, outcome, asked, panic_on_receive);
                        true
                    });
                    if !done && !mine.is_stale() {
                        // La réception a paniqué : l'erreur est affichée, la recherche est finie quand même.
                        model.command("LauncherModel (résultat)", |m| m.set_busy(false));
                    }
                });
                if queued.is_ok() {
                    delivered.fetch_add(1, SeqCst);
                    DELIVERED.fetch_add(1, SeqCst);
                } else {
                    ORPHANS.fetch_add(1, SeqCst);
                }
            };
            let generation = this.as_mut().rust_mut().pool.get_or_insert_default().submit(work, publish);
            this.set_busy(true);
            generation as i32
        })
    }

    /// Fin d'une recherche, dans le fil de Qt. Chaque signal peut donner la main à un gestionnaire QML qui relance une
    /// recherche : après chacun, on revérifie que c'est encore notre tour.
    fn receive(
        mut self: Pin<&mut Self>,
        token: Token,
        outcome: Outcome<(String, Vec<usize>)>,
        asked: Option<Arc<Catalog>>,
        panic_on_receive: bool,
    ) {
        if token.is_stale() {
            return; // une demande plus récente est partie pendant l'attente dans la file
        }
        if faults::BUILT && panic_on_receive {
            panic!("panique provoquée par l'autotest à la réception");
        }
        let errors = self.errors;
        let found = match outcome {
            Outcome::Panicked(text) => {
                self.as_mut().set_error(&format!("recherche : {text}"));
                false
            }
            Outcome::Done((text, mut rows)) => {
                // Les favoris ont pu changer pendant la recherche : le résultat porterait sur l'ancien catalogue.
                if let (Some(now), Some(then)) = (&self.catalog, &asked)
                    && !Arc::ptr_eq(now, then)
                {
                    rows = now.filter(&text);
                }
                self.as_mut().show(QString::from(text.as_str()), &rows);
                if token.is_stale() {
                    return;
                }
                self.as_mut().clear_error(errors);
                true
            }
        };
        if token.is_stale() {
            return;
        }
        self.as_mut().set_busy(false);
        if found && !token.is_stale() {
            self.published(token.generation() as i32);
        }
    }

    pub fn toggle_favorite(self: Pin<&mut Self>, row: i32) -> bool {
        self.command("LauncherModel.toggleFavorite", |mut this| {
            // L'élément est choisi maintenant : une fois la commande différée, la ligne en montrerait un autre.
            let Some(id) = usize::try_from(row).ok().and_then(|row| this.results.id_at(row)) else {
                this.set_error(&CatalogError::NoSuchRow(row.into()).to_string());
                return false;
            };
            if !this.as_mut().postpone(move |m| m.toggle(id)) {
                this.toggle(id);
            }
            true
        })
    }

    fn toggle(mut self: Pin<&mut Self>, id: usize) {
        let errors = self.errors;
        let Some(mut catalog) = self.catalog.as_deref().cloned() else { return };
        catalog.toggle_favorite(id);
        // Sans requête, la liste est celle des favoris : elle change. Sinon, seul le rôle de la ligne change.
        let favorites = self.query.to_string().trim().is_empty();
        let steps = if favorites { self.results.transition(&catalog.filter("")) } else { Vec::new() };
        let row = self.results.rows().iter().position(|r| *r == id);
        // L'état complet d'abord, les signaux ensuite : un gestionnaire QML ne voit jamais un entre-deux.
        self.as_mut().rust_mut().catalog = Some(Arc::new(catalog));
        if favorites {
            self.as_mut().apply(steps);
        } else if let Some(row) = row {
            let at = self.index(row as i32, 0, &QModelIndex::default());
            self.as_mut().data_changed(&at, &at, &QList::from(&[FAVORITE][..]));
        }
        self.clear_error(errors);
    }

    fn value(&self, row: i32, role: i32) -> Option<QVariant> {
        let (catalog, id) = (self.catalog.as_ref()?, self.results.id_at(usize::try_from(row).ok()?)?);
        let entry = catalog.entry(id)?;
        let text = match role {
            NAME => &entry.name,
            DESCRIPTION => &entry.description,
            ICON => &entry.icon,
            KIND => &entry.kind,
            FAVORITE => return Some(QVariant::from(&catalog.is_favorite(id))),
            _ => return None,
        };
        Some(QVariant::from(&QString::from(text.as_str())))
    }

    pub fn get(&self, row: i32) -> QMap<QMapPair_QString_QVariant> {
        guard("LauncherModel.get", || {
            let mut map = QMap::<QMapPair_QString_QVariant>::default();
            for (role, name) in ROLES {
                if let Some(value) = self.value(row, role) {
                    map.insert(QString::from(name), value);
                }
            }
            map
        })
        .unwrap_or_default()
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        guard("LauncherModel.data", || self.value(index.row(), role)).ok().flatten().unwrap_or_default()
    }

    pub fn row_count(&self, parent: &QModelIndex) -> i32 {
        guard("LauncherModel.rowCount", || if parent.is_valid() { 0 } else { self.results.rows().len() as i32 })
            .unwrap_or(0)
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        guard("LauncherModel.roleNames", || {
            let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
            for (role, name) in ROLES {
                roles.insert(role, QByteArray::from(name));
            }
            roles
        })
        .unwrap_or_default()
    }
}

/// Autotest (`Fault::Storm`) : met dans la file sans s'arrêter, jusqu'à ce que l'objet soit détruit au milieu. La file
/// accepte, puis refuse : la destruction a croisé la mise en file elle-même.
fn flood(qt: &cxx_qt::CxxQtThread<qobject::LauncherModel>) {
    let (mut accepted, mut calls) = (0, std::collections::VecDeque::with_capacity(64));
    let mut unpaced = 100; // mises en file sans pause : assez pour croiser la destruction, sans remplir la mémoire
    while accepted < 1_000_000 {
        let enter = Instant::now();
        let ok = qt.queue(|_| {}).is_ok();
        let exit = Instant::now(); // tout de suite : rien d'autre ne doit compter comme « en cours »
        if calls.len() == 64 {
            calls.pop_front();
        }
        calls.push_back((enter, exit));
        if !ok {
            break;
        }
        accepted += 1;
        STORM.store(accepted, SeqCst);
        if STRIKING.swap(false, SeqCst) {
            unpaced = accepted + 1000;
        }
        if accepted > unpaced {
            // Le fil de Qt a pris du retard : on n'empile pas, sinon la mesure de mémoire verrait la file.
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    LONGEST_STORM.fetch_max(accepted, SeqCst);
    *LAST_CALLS.lock().unwrap_or_else(|e| e.into_inner()) = calls.into();
    CROSSED.fetch_add(usize::from(accepted > 0 && accepted < 1_000_000), SeqCst);
}
