//! Le catalogue vu par QML : un `QAbstractListModel` écrit en Rust, au-dessus de `s1c_core`.

use crate::guard::guard;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant, QModelIndex, QString, QVariant,
};
use s1c_core::{Catalog, Change, CoreError, Outcome, Pool, Results, Token};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod qobject {
    // SAFETY: types et fonctions de cxx-qt-lib et de Qt, aux signatures vérifiées par le compilateur C++.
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
    // SAFETY: QAbstractListModel n'est utilisé que comme classe de base, dans le fil de Qt.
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
        type CatalogModel = super::CatalogModelRust;

        #[cxx_name = "setQuery"]
        fn set_query(self: Pin<&mut CatalogModel>, query: QString);
        #[qinvokable]
        fn get(self: &CatalogModel, row: i32) -> QMap_QString_QVariant;
        #[qinvokable]
        fn select(self: Pin<&mut CatalogModel>, row: i32) -> bool;
        #[qinvokable]
        #[cxx_name = "toggleFavorite"]
        fn toggle_favorite(self: Pin<&mut CatalogModel>, row: i32) -> bool;
        /// Filtre dans un fil de travail, après `delay_ms` de travail simulé. La dernière demande gagne.
        /// Rend la génération de la demande (0 si elle n'est pas partie).
        #[qinvokable]
        #[cxx_name = "searchAsync"]
        fn search_async(self: Pin<&mut CatalogModel>, query: &QString, delay_ms: i32) -> i32;
        /// Émis dans le fil de Qt à chaque résultat appliqué, avec sa génération.
        #[qsignal]
        fn published(self: Pin<&mut CatalogModel>, generation: i32);

        #[qinvokable]
        #[cxx_override]
        fn data(self: &CatalogModel, index: &QModelIndex, role: i32) -> QVariant;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &CatalogModel, parent: &QModelIndex) -> i32;
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &CatalogModel) -> QHash_i32_QByteArray;

        /// # Safety
        /// Toujours suivi de `end_insert_rows` ; seul `apply` l'appelle.
        #[inherit]
        #[cxx_name = "beginInsertRows"]
        unsafe fn begin_insert_rows(self: Pin<&mut CatalogModel>, parent: &QModelIndex, first: i32, last: i32);
        /// # Safety
        /// Toujours précédé de `begin_insert_rows`.
        #[inherit]
        #[cxx_name = "endInsertRows"]
        unsafe fn end_insert_rows(self: Pin<&mut CatalogModel>);
        /// # Safety
        /// Toujours suivi de `end_remove_rows` ; seul `apply` l'appelle.
        #[inherit]
        #[cxx_name = "beginRemoveRows"]
        unsafe fn begin_remove_rows(self: Pin<&mut CatalogModel>, parent: &QModelIndex, first: i32, last: i32);
        /// # Safety
        /// Toujours précédé de `begin_remove_rows`.
        #[inherit]
        #[cxx_name = "endRemoveRows"]
        unsafe fn end_remove_rows(self: Pin<&mut CatalogModel>);
    }

    // SAFETY: signal et méthode hérités, sans précondition au-delà du fil de Qt, garanti par `Pin<&mut Self>`.
    unsafe extern "RustQt" {
        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut CatalogModel>, from: &QModelIndex, to: &QModelIndex, roles: &QList_i32);
        #[inherit]
        fn index(self: &CatalogModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
    }

    impl cxx_qt::Threading for CatalogModel {}
    impl UniquePtr<CatalogModel> {}

    #[namespace = "rust::cxxqtlib1"]
    // SAFETY: `make_unique` rend un objet neuf, possédé par l'appelant.
    unsafe extern "C++" {
        include!("cxx-qt-lib/common.h");
        #[rust_name = "new_catalog_model"]
        fn make_unique() -> UniquePtr<CatalogModel>;
    }
}

cxx_qt::impl_transitive_cast!(qobject::CatalogModel, qobject::QAbstractListModel, cxx_qt::QObject);

const NAME: i32 = 257; // Qt::UserRole + 1
const DESCRIPTION: i32 = 258;
const ICON: i32 = 259;
const KIND: i32 = 260;
const FAVORITE: i32 = 261;
const ROLES: [(i32, &str); 5] =
    [(NAME, "name"), (DESCRIPTION, "description"), (ICON, "icon"), (KIND, "kind"), (FAVORITE, "favorite")];

static CATALOG: OnceLock<Arc<Catalog>> = OnceLock::new();

/// À appeler avant de créer un modèle.
pub fn install_catalog(catalog: Catalog) {
    let _ = CATALOG.set(Arc::new(catalog));
}

pub struct CatalogModelRust {
    query: QString,
    count: i32,
    selected_row: i32,
    busy: bool,
    error_text: QString,
    catalog: Option<Arc<Catalog>>,
    results: Results,
    commands: u64, // numéro de la dernière commande reçue : une plus récente l'emporte toujours
    pub(crate) delivered: Arc<AtomicUsize>, // résultats de ce modèle mis dans la file de Qt
    applying: bool, // des lignes sont en train de changer : toute autre modification attend
    pool: Option<Pool>, // créé à la première recherche asynchrone : la scène n'en paie rien
}

static CREATED: AtomicUsize = AtomicUsize::new(0);
static DESTROYED: AtomicUsize = AtomicUsize::new(0);
static WRONG_THREAD: AtomicUsize = AtomicUsize::new(0);
static QT_THREAD: OnceLock<ThreadId> = OnceLock::new();
static DELIVERED: AtomicUsize = AtomicUsize::new(0); // résultats mis dans la file d'un objet vivant
pub static STORM: AtomicUsize = AtomicUsize::new(0); // autotest : mises en file acceptées par la rafale en cours
/// Autotest : entrée et sortie des derniers appels de mise en file de la rafale.
pub static LAST_CALLS: Mutex<Vec<(Instant, Instant)>> = Mutex::new(Vec::new());
pub static LONGEST_STORM: AtomicUsize = AtomicUsize::new(0); // plus grand nombre d'événements empilés par une rafale
static CROSSED: AtomicUsize = AtomicUsize::new(0); // rafales interrompues par la destruction
pub static HOLDING: AtomicUsize = AtomicUsize::new(0); // autotest : publications en attente de mise en file
static ORPHANS: AtomicUsize = AtomicUsize::new(0); // résultats arrivés après la destruction de l'objet

/// Créés, détruits, accès hors du fil de Qt, résultats livrés, résultats orphelins, rafales coupées par la destruction.
#[cfg(feature = "selftest")]
pub fn lifetimes() -> [usize; 6] {
    [&CREATED, &DESTROYED, &WRONG_THREAD, &DELIVERED, &ORPHANS, &CROSSED].map(|c| c.load(SeqCst))
}

impl Drop for CatalogModelRust {
    fn drop(&mut self) {
        DESTROYED.fetch_add(1, SeqCst);
        if QT_THREAD.get() != Some(&std::thread::current().id()) {
            WRONG_THREAD.fetch_add(1, SeqCst);
        }
    }
}

impl Default for CatalogModelRust {
    fn default() -> Self {
        CREATED.fetch_add(1, SeqCst);
        let initial = guard("création du modèle", || {
            QT_THREAD.get_or_init(|| std::thread::current().id()); // le premier modèle naît dans `main`
            let catalog = CATALOG.get().cloned();
            let results = Results::new(catalog.as_ref().map(|c| c.filter("")).unwrap_or_default());
            (catalog, results)
        });
        let error_text = initial.as_ref().err().map(QString::from).unwrap_or_default();
        let (catalog, results) = initial.unwrap_or_default();
        Self {
            query: QString::default(),
            count: results.rows().len() as i32,
            selected_row: results.selected().map_or(-1, |r| r as i32),
            busy: false,
            error_text,
            catalog,
            results,
            commands: 0,
            delivered: Arc::default(),
            applying: false,
            pool: None,
        }
    }
}

impl qobject::CatalogModel {
    /// Enferme une commande entière ; une panique devient `errorText`, et l'état d'avant reste.
    fn command<T: Default>(mut self: Pin<&mut Self>, what: &str, f: impl FnOnce(Pin<&mut Self>) -> T) -> T {
        if QT_THREAD.get() != Some(&std::thread::current().id()) {
            WRONG_THREAD.fetch_add(1, SeqCst); // toute modification passe ici : l'affinité est vérifiée à chaque fois
        }
        match guard(what, || f(self.as_mut())) {
            Ok(value) => value,
            Err(text) => {
                let _ = guard(what, || self.set_error(&text));
                T::default()
            }
        }
    }

    /// Un signal de lignes peut rappeler le modèle (QML réentrant). Modifier les lignes à ce moment corromprait la
    /// transition en cours : la commande est remise dans la file de Qt et passe juste après.
    fn postpone(self: Pin<&mut Self>, f: impl FnOnce(Pin<&mut Self>) + Send + 'static) -> bool {
        self.applying && self.qt_thread().queue(move |model| drop(guard("commande différée", || f(model)))).is_ok()
    }

    pub fn set_query(self: Pin<&mut Self>, query: QString) {
        self.command("query", |mut this| {
            let text = query.to_string();
            let later = text.clone();
            if this.as_mut().postpone(move |m| m.set_query(QString::from(&later))) {
                return;
            }
            // D'abord : une recherche en cours est périmée, même si la requête affichée est déjà la bonne.
            this.as_mut().rust_mut().commands += 1;
            let mine = this.commands;
            this.as_mut().invalidate();
            // `busyChanged` a pu donner la main à un gestionnaire qui a lancé une commande plus récente : elle gagne.
            if this.commands != mine || this.query == query {
                return;
            }
            if cfg!(feature = "selftest") && text == "!panic" {
                panic!("panique demandée par le test");
            }
            let rows = this.catalog.as_ref().map(|c| c.filter(&text)).unwrap_or_default();
            this.show(query, &rows);
        })
    }

    fn invalidate(mut self: Pin<&mut Self>) {
        if let Some(pool) = &self.pool {
            pool.cancel();
        }
        self.as_mut().set_busy(false);
    }

    /// Affiche un résultat. Tout ce qui peut paniquer est calculé avant la première modification.
    fn show(mut self: Pin<&mut Self>, query: QString, rows: &[usize]) {
        let steps = self.results.transition(rows);
        let changed = self.query != query;
        self.as_mut().rust_mut().query = query;
        self.as_mut().apply(steps);
        if changed {
            self.query_changed();
        }
    }

    /// Seul endroit qui modifie les lignes. Entre `begin` et `end`, il n'y a qu'une affectation.
    fn apply(mut self: Pin<&mut Self>, steps: Vec<(Change, Results)>) {
        self.as_mut().rust_mut().applying = true;
        for (change, next) in steps {
            let root = QModelIndex::default();
            // SAFETY: chaque `begin` est suivi de son `end`, dans le fil de Qt, sans code qui puisse paniquer ni
            // modifier les lignes entre les deux (`applying`).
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
        if self.error_text.to_string() != text {
            self.as_mut().rust_mut().error_text = QString::from(text);
            self.error_text_changed();
        }
    }

    pub fn select(self: Pin<&mut Self>, row: i32) -> bool {
        self.command("select", |mut this| {
            let done =
                !this.applying && usize::try_from(row).is_ok_and(|row| this.as_mut().rust_mut().results.select(row));
            this.sync_selection();
            done
        })
    }

    pub fn search_async(self: Pin<&mut Self>, query: &QString, delay_ms: i32) -> i32 {
        self.command("searchAsync", |mut this| {
            let text = query.to_string();
            let later = text.clone();
            if this.as_mut().postpone(move |m| {
                let _ = m.search_async(&QString::from(&later), delay_ms);
            }) {
                return 0;
            }
            this.as_mut().rust_mut().commands += 1;
            let qt = this.qt_thread();
            let (delivered, storm) = (this.delivered.clone(), cfg!(feature = "selftest") && text == "!storm");
            let asked = this.catalog.clone();
            let catalog = asked.clone();
            let work = move |token: &Token| {
                if cfg!(feature = "selftest") && text == "!panic" {
                    panic!("panique demandée par le test");
                }
                // « ! » : travail qui ignore l'annulation (test), pour de vraies fins dans le désordre.
                let stubborn = cfg!(feature = "selftest") && text.starts_with('!');
                let until = Instant::now() + Duration::from_millis(delay_ms.max(0) as u64);
                while Instant::now() < until {
                    if token.is_stale() && !stubborn {
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                let text = if stubborn { text[1..].to_string() } else { text };
                let rows = match catalog {
                    Some(c) => c.filter_while(&text, || !token.is_stale())?,
                    None => Vec::new(),
                };
                Some((text, rows))
            };
            let hold = cfg!(feature = "selftest") && query.to_string() == "!hold";
            let publish = move |token: Token, outcome: Outcome<(String, Vec<usize>)>| {
                if hold {
                    // Test : laisse à l'objet le temps d'être détruit juste avant la mise en file.
                    HOLDING.fetch_add(1, SeqCst);
                    std::thread::sleep(Duration::from_millis(5));
                }
                // Une erreur ici veut dire que l'objet Qt est détruit : le résultat n'intéresse plus personne.
                if storm {
                    // Test : met en file sans s'arrêter, jusqu'à ce que l'objet soit détruit au milieu. La file accepte, puis
                    // refuse : la destruction a croisé la mise en file elle-même.
                    let mut accepted = 0;
                    let mut calls = std::collections::VecDeque::with_capacity(64);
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
                        if accepted > 100 {
                            // Le fil de Qt a pris du retard : on n'empile pas, sinon la mesure de mémoire verrait la file.
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                    LONGEST_STORM.fetch_max(accepted, SeqCst);
                    *LAST_CALLS.lock().unwrap_or_else(|e| e.into_inner()) = calls.into();
                    CROSSED.fetch_add((accepted > 0 && accepted < 1_000_000) as usize, SeqCst);
                    return;
                }
                let queued = qt.queue(move |mut model| {
                    let mine = token.clone();
                    let done = model.as_mut().command("recherche", |m| {
                        m.receive(token, outcome, asked);
                        true
                    });
                    if !done && !mine.is_stale() {
                        // La réception a paniqué : l'erreur est affichée, la recherche est finie quand même.
                        model.command("recherche", |m| m.set_busy(false));
                    }
                });
                if queued.is_ok() {
                    delivered.fetch_add(1, SeqCst);
                }
                if queued.is_err() { &ORPHANS } else { &DELIVERED }.fetch_add(1, SeqCst);
            };
            let generation = this.as_mut().rust_mut().pool.get_or_insert_default().submit(work, publish);
            this.set_busy(true);
            generation as i32
        })
    }

    /// Fin d'une recherche, dans le fil de Qt. Un gestionnaire QML peut en relancer une à chaque signal : on revérifie.
    fn receive(
        mut self: Pin<&mut Self>,
        token: Token,
        outcome: Outcome<(String, Vec<usize>)>,
        asked: Option<Arc<Catalog>>,
    ) {
        if token.is_stale() {
            return; // une demande plus récente est partie pendant l'attente dans la file
        }
        if cfg!(feature = "selftest") && matches!(&outcome, Outcome::Done((text, _)) if text == "late-panic") {
            panic!("panique à la réception");
        }
        let error = match outcome {
            Outcome::Panicked(text) => format!("recherche : {text}"),
            Outcome::Done((text, mut rows)) => {
                // Les favoris ont pu changer pendant la recherche : le résultat porterait sur l'ancien catalogue.
                if let (Some(now), Some(then)) = (&self.catalog, &asked)
                    && !Arc::ptr_eq(now, then)
                {
                    rows = now.filter(&text);
                }
                self.as_mut().show(QString::from(&text), &rows);
                String::new()
            }
        };
        if token.is_stale() {
            return;
        }
        // Chaque signal peut relancer une recherche : après chacun, on revérifie que c'est encore notre tour.
        self.as_mut().set_error(&error);
        if token.is_stale() {
            return;
        }
        self.as_mut().set_busy(false);
        if error.is_empty() && !token.is_stale() {
            self.published(token.generation() as i32);
        }
    }

    pub fn toggle_favorite(self: Pin<&mut Self>, row: i32) -> bool {
        self.command("toggleFavorite", |mut this| {
            if this.as_mut().postpone(move |m| {
                let _ = m.toggle_favorite(row);
            }) {
                return true;
            }
            let Some(id) = usize::try_from(row).ok().and_then(|row| this.results.id_at(row)) else {
                this.set_error(&CoreError::NoSuchRow(row as usize).to_string());
                return false;
            };
            let Some(mut catalog) = this.catalog.as_deref().cloned() else { return false };
            catalog.toggle_favorite(id);
            let rows = this.query.to_string().trim().is_empty().then(|| catalog.filter(""));
            // L'état complet d'abord, les signaux ensuite : un gestionnaire QML ne voit jamais un entre-deux.
            this.as_mut().rust_mut().catalog = Some(Arc::new(catalog));
            if let Some(rows) = rows {
                let query = this.query.clone();
                this.as_mut().show(query, &rows);
            } else {
                let at = this.index(row, 0, &QModelIndex::default());
                this.as_mut().data_changed(&at, &at, &QList::from(&[FAVORITE][..]));
            }
            this.set_error("");
            true
        })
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
        Some(QVariant::from(&QString::from(text)))
    }

    pub fn get(&self, row: i32) -> QMap<QMapPair_QString_QVariant> {
        guard("get", || {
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
        guard("data", || self.value(index.row(), role)).ok().flatten().unwrap_or_default()
    }

    pub fn row_count(&self, parent: &QModelIndex) -> i32 {
        guard("rowCount", || if parent.is_valid() { 0 } else { self.results.rows().len() as i32 }).unwrap_or(0)
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        guard("roleNames", || {
            let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
            for (role, name) in ROLES {
                roles.insert(role, QByteArray::from(name));
            }
            roles
        })
        .unwrap_or_default()
    }
}
