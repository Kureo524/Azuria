use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::core::*;

#[derive(Clone, Copy, Debug)]
pub struct Monitor {
    pub handle: HMONITOR,
    pub rect: RECT, // pixels physiques
    pub scale: f32,
    pub refresh_hz: u32,
}

/// Tous les écrans, l'écran principal d'abord. Toute erreur d'API arrête l'appelant. Déclare d'abord le processus
/// « DPI par écran v2 » : sinon les rectangles seraient virtualisés (constaté avec winit, qui le fait plus tard).
pub fn enumerate() -> Result<Vec<Monitor>> {
    // SAFETY: réglage du processus et lecture du fil courant, sans pointeur.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext()) != DPI_AWARENESS_PER_MONITOR_AWARE {
            return Err(Error::new(E_FAIL, "le processus n'est pas DPI par écran"));
        }
    }
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` est l'adresse de `raw` ci-dessous, emprunté par personne d'autre pendant l'énumération, qui est
        // synchrone ; Windows garantit que `r` pointe sur un RECT pendant l'appel.
        unsafe { (*(data.0 as *mut Vec<(HMONITOR, RECT)>)).push((h, *r)) };
        true.into()
    }
    let mut raw: Vec<(HMONITOR, RECT)> = Vec::new();
    // SAFETY: `cb` ne garde pas l'adresse de `raw`, qui vit jusqu'à la fin de l'appel synchrone.
    unsafe { EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut raw as *mut _ as isize)).ok()? };
    if raw.is_empty() {
        return Err(Error::new(E_FAIL, "aucun écran"));
    }
    let mut out = Vec::new();
    for (h, rect) in raw {
        // SAFETY: `h` vient de l'énumération ; un écran débranché entre-temps donne une erreur. Structures locales, tailles
        // déclarées.
        unsafe {
            let (mut dx, mut dy) = (0, 0);
            GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy)?;
            let mut mi = MONITORINFOEXW::default();
            mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).ok()?;
            let mut dm = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            EnumDisplaySettingsW(PCWSTR(mi.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).ok()?;
            out.push(Monitor { handle: h, rect, scale: dx as f32 / 96.0, refresh_hz: dm.dmDisplayFrequency });
        }
    }
    out.sort_by_key(|m| !(m.rect.left <= 0 && m.rect.top <= 0 && m.rect.right > 0 && m.rect.bottom > 0));
    Ok(out)
}

/// Écran qui contient le point (pixels physiques), sinon l'écran principal.
pub fn at(monitors: &[Monitor], x: i32, y: i32) -> Monitor {
    *monitors
        .iter()
        .find(|m| x >= m.rect.left && x < m.rect.right && y >= m.rect.top && y < m.rect.bottom)
        .unwrap_or(&monitors[0])
}
