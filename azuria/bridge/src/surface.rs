//! Surface des fenêtres et arrêt de l'application (C++ : `include/azuria/surface.h`).

#[cxx_qt::bridge(namespace = "azuria")]
pub mod ffi {
    unsafe extern "C++" {
        include!("azuria/surface.h");
        /// Nombre d'échantillons de l'anticrénelage de toutes les fenêtres. À appeler avant de créer une fenêtre.
        fn set_default_samples(samples: i32);
        /// Demande l'arrêt de la boucle d'événements, depuis n'importe quel fil.
        fn request_quit();
    }
}
