//! Les écrans branchés, en vrais pixels.

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONULL, MONITORINFO, MONITORINFOEXW,
    MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::{BOOL, Result};

/// Un écran : nom, bords (gauche, haut, droite, bas), échelle, principal ou non.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: String,
    pub bounds: (i32, i32, i32, i32),
    pub scale: f64,
    pub primary: bool,
}

/// Les écrans, de gauche à droite puis de haut en bas. Un écran débranché pendant la lecture est ignoré : Windows annonce
/// ensuite le changement, et on relit.
pub fn list() -> Result<Vec<Monitor>> {
    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, into: LPARAM) -> BOOL {
        // SAFETY: `into` est le vecteur passé plus bas, vivant et à nous seuls pendant l'énumération, qui est synchrone.
        unsafe { (*(into.0 as *mut Vec<HMONITOR>)).push(monitor) };
        true.into()
    }
    // Sans cela, un programme sans manifeste (les tests) verrait des pixels mis à l'échelle.
    // SAFETY: ne touche que le fil courant ; le contexte d'avant est remis à la fin.
    let before = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: rappel synchrone, qui ne reçoit que le vecteur ci-dessus.
    let done = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut handles as isize)) }.ok();
    let mut found: Vec<Monitor> = handles.into_iter().filter_map(describe).collect();
    // SAFETY: contexte rendu par le premier appel.
    unsafe { SetThreadDpiAwarenessContext(before) };
    done?;
    found.sort_by_key(|m| (m.bounds.0, m.bounds.1));
    Ok(found)
}

/// L'écran où se trouve cette fenêtre. `None` si elle est hors de tout écran, ou disparue.
pub(crate) fn under(window: HWND) -> Option<Monitor> {
    // SAFETY: lecture sans précondition ; hors de tout écran, elle rend une valeur nulle, dont la description échoue.
    describe(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONULL) })
}

fn describe(monitor: HMONITOR) -> Option<Monitor> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: MONITORINFOEXW commence par MONITORINFO, et `cbSize` annonce la taille entière.
    unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) }.ok().ok()?;
    let (mut x, mut y) = (0, 0);
    // SAFETY: deux entiers à nous.
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.ok()?;
    let name = &info.szDevice;
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    let r = info.monitorInfo.rcMonitor;
    Some(Monitor {
        id: String::from_utf16_lossy(&name[..end]),
        bounds: (r.left, r.top, r.right, r.bottom),
        scale: f64::from(x) / 96.0,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_screens_are_distinct_and_one_is_primary() {
        let screens = super::list().unwrap();
        println!("{screens:?}");
        if screens.is_empty() {
            return; // session sans écran
        }
        assert_eq!(screens.iter().filter(|s| s.primary).count(), 1);
        for (i, s) in screens.iter().enumerate() {
            let (left, top, right, bottom) = s.bounds;
            assert!(right > left && bottom > top && s.scale >= 1.0, "{s:?}");
            assert!(screens[..i].iter().all(|other| other.id != s.id));
            assert!(!s.primary || (left, top) == (0, 0), "l'écran principal est à l'origine");
        }
    }
}
