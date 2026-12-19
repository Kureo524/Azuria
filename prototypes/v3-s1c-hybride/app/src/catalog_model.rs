//! Le catalogue vu par QML : un `QAbstractListModel` écrit en Rust, au-dessus de `s1c_core`.

use crate::guard::guard;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant, QModelIndex, QString, QVariant,
};
use s1c_core::{Catalog, Change, CoreError, Outcome, Pool, Results, Token, diff};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, OnceLock};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

#[cxx_qt::bridge]
pub mod qobject {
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
    pool: Option<Pool>, // créé à la première recherche asynchrone : la scène n'en paie rien
}

static CREATED: AtomicUsize = AtomicUsize::new(0);
static DESTROYED: AtomicUsize = AtomicUsize::new(0);
static WRONG_THREAD: AtomicUsize = AtomicUsize::new(0);
static QT_THREAD: OnceLock<ThreadId> = OnceLock::new();

/// (créés, détruits, détruits hors du fil de Qt)
#[cfg(feature = "selftest")]
pub fn lifetimes() -> (usize, usize, usize) {
    (CREATED.load(SeqCst), DESTROYED.load(SeqCst), WRONG_THREAD.load(SeqCst))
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
        QT_THREAD.get_or_init(|| std::thread::current().id()); // le premier modèle naît dans `main`
        let catalog = CATALOG.get().cloned();
        let results = Results::new(catalog.as_ref().map(|c| c.filter("")).unwrap_or_default());
        Self {
            query: QString::default(),
            count: results.rows().len() as i32,
            selected_row: results.selected().map_or(-1, |r| r as i32),
            busy: false,
            error_text: QString::default(),
            catalog,
            results,
            pool: None,
        }
    }
}

impl qobject::CatalogModel {
    pub fn set_query(mut self: Pin<&mut Self>, query: QString) {
        if self.query == query {
            return;
        }
        let computed = guard("query", || {
            if let Some(pool) = &self.pool {
                pool.cancel(); // une recherche en cours est périmée
            }
            let text = query.to_string();
            if cfg!(feature = "selftest") && text == "!panic" {
                panic!("panique demandée par le test");
            }
            self.catalog.as_ref().map(|c| c.filter(&text)).unwrap_or_default()
        });
        let rows = match computed {
            Ok(rows) => rows,
            Err(text) => return self.set_error(&text),
        };
        self.as_mut().rust_mut().query = query;
        self.as_mut().apply(&rows);
        self.as_mut().finish_search();
        self.query_changed();
    }

    /// Seul endroit qui modifie les lignes. Tout est calculé avant `begin…` : entre `begin` et `end`, il n'y a qu'une
    /// affectation, qui ne peut pas paniquer.
    fn apply(mut self: Pin<&mut Self>, rows: &[usize]) {
        let steps = guard("diff", || {
            let mut state = self.results.clone();
            diff(self.results.rows(), rows)
                .into_iter()
                .map(|change| {
                    state.apply(&change);
                    (change, state.clone())
                })
                .collect::<Vec<_>>()
        });
        for (change, next) in steps.unwrap_or_default() {
            let root = QModelIndex::default();
            // SAFETY : chaque `begin` est suivi de son `end`, dans le fil de Qt, sans code qui puisse paniquer.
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

    pub fn select(mut self: Pin<&mut Self>, row: i32) -> bool {
        let done = usize::try_from(row).is_ok_and(|row| self.as_mut().rust_mut().results.select(row));
        self.sync_selection();
        done
    }

    pub fn search_async(mut self: Pin<&mut Self>, query: &QString, delay_ms: i32) -> i32 {
        let qt = self.qt_thread();
        let (text, catalog) = (query.to_string(), self.catalog.clone());
        let work = move |token: &Token| {
            if cfg!(feature = "selftest") && text == "!panic" {
                panic!("panique demandée par le test");
            }
            let until = Instant::now() + Duration::from_millis(delay_ms.max(0) as u64);
            while Instant::now() < until {
                if token.is_stale() {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let rows = catalog.map(|c| c.filter(&text)).unwrap_or_default();
            Some((text, rows))
        };
        let publish = move |token: Token, outcome: Outcome<(String, Vec<usize>)>| {
            // Une erreur ici veut dire que l'objet Qt est détruit : le résultat n'intéresse plus personne.
            let _ = qt.queue(move |mut model| {
                if token.is_stale() {
                    return; // une demande plus récente est partie pendant l'attente dans la file
                }
                match outcome {
                    Outcome::Done((text, rows)) => {
                        model.as_mut().rust_mut().query = QString::from(&text);
                        model.as_mut().apply(&rows);
                        model.as_mut().set_error("");
                        model.as_mut().query_changed();
                        model.as_mut().published(token.generation() as i32);
                    }
                    Outcome::Panicked(text) => model.as_mut().set_error(&format!("recherche : {text}")),
                }
                model.finish_search();
            });
        };
        let submitted =
            guard("searchAsync", || self.as_mut().rust_mut().pool.get_or_insert_default().submit(work, publish));
        match submitted {
            Ok(generation) => {
                if !self.busy {
                    self.as_mut().rust_mut().busy = true;
                    self.busy_changed();
                }
                generation as i32
            }
            Err(text) => {
                self.set_error(&text);
                0
            }
        }
    }

    pub fn toggle_favorite(mut self: Pin<&mut Self>, row: i32) -> bool {
        let Some(id) = usize::try_from(row).ok().and_then(|row| self.results.id_at(row)) else {
            self.set_error(&CoreError::NoSuchRow(row as usize).to_string());
            return false;
        };
        self.as_mut().set_error("");
        if let Some(catalog) = &mut self.as_mut().rust_mut().catalog {
            Arc::make_mut(catalog).toggle_favorite(id);
        }
        if self.query.to_string().trim().is_empty() {
            let rows = self.catalog.as_ref().map(|c| c.filter("")).unwrap_or_default();
            self.apply(&rows);
        } else {
            let at = self.index(row, 0, &QModelIndex::default());
            self.data_changed(&at, &at, &QList::from(&[FAVORITE][..]));
        }
        true
    }

    /// Dernière erreur, visible dans l'interface ; vide quand tout va bien.
    fn set_error(mut self: Pin<&mut Self>, text: &str) {
        if self.error_text.to_string() != text {
            self.as_mut().rust_mut().error_text = QString::from(text);
            self.error_text_changed();
        }
    }

    fn finish_search(mut self: Pin<&mut Self>) {
        if self.busy {
            self.as_mut().rust_mut().busy = false;
            self.busy_changed();
        }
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
        let mut map = QMap::<QMapPair_QString_QVariant>::default();
        for (role, name) in ROLES {
            if let Some(value) = guard("get", || self.value(row, role)).ok().flatten() {
                map.insert(QString::from(name), value);
            }
        }
        map
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        guard("data", || self.value(index.row(), role)).ok().flatten().unwrap_or_default()
    }

    pub fn row_count(&self, parent: &QModelIndex) -> i32 {
        if parent.is_valid() { 0 } else { self.results.rows().len() as i32 }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in ROLES {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }
}
