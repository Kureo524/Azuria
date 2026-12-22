//! Mise à l'échelle par écran.
//!
//! Azuria place son cadre en pixels physiques, écran par écran (125 % et 300 % côte à côte sur la machine de test).
//! Il doit donc tourner en « Per-Monitor V2 ». C'est déclaré dans le manifeste de l'exécutable (`app/azuria.manifest`),
//! avant tout code, et non par un appel tardif : ici, on vérifie seulement que c'est bien le cas.

use windows::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetThreadDpiAwarenessContext,
};

/// Vrai si le fil courant est en Per-Monitor V2.
pub fn is_per_monitor_v2() -> bool {
    // SAFETY: deux appels sans précondition ; le contexte rendu est une valeur, pas une poignée à libérer.
    unsafe { AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
        .as_bool()
}
