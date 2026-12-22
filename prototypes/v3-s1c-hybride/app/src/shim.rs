#[cxx_qt::bridge]
pub mod ffi {
    // SAFETY: fonctions de shim.cpp. Aucune ne lève d'exception (Qt n'en utilise pas) ; celles qui prennent un pointeur
    // sont `unsafe` et disent leur contrat.
    unsafe extern "C++" {
        include!("s1c-app/src/shim.h");
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;
        include!(<QtCore/QObject>);
        type QObject = cxx_qt::QObject;
        type QQuickWindow;

        #[rust_name = "prepare_qt"]
        fn prepareQt();
        #[rust_name = "add_font"]
        fn addFont(path: &QString) -> bool;
        /// # Safety
        /// `object` doit vivre plus longtemps que `engine`.
        #[rust_name = "set_context_object"]
        unsafe fn setContextObject(engine: Pin<&mut QQmlApplicationEngine>, name: &QString, object: *mut QObject);
        #[rust_name = "set_context_json"]
        fn setContextJson(engine: Pin<&mut QQmlApplicationEngine>, name: &QString, json: &QByteArray) -> bool;
        #[rust_name = "load_window"]
        fn loadWindow(engine: Pin<&mut QQmlApplicationEngine>, module: &QString, name: &QString) -> *mut QQuickWindow;
        /// # Safety
        /// `window` doit être une fenêtre vivante. `callback` est appelé dans le fil de rendu.
        #[rust_name = "on_frame_swapped"]
        unsafe fn onFrameSwapped(window: *mut QQuickWindow, callback: fn());
        type QQuickItem;
        /// Remet les lignes d'une liste dans l'ordre de leur propriété « index ».
        #[rust_name = "order_by_index"]
        fn orderByIndex(rows: Pin<&mut QQuickItem>);
        #[rust_name = "quit_app"]
        fn quitApp(code: i32);
    }
}
