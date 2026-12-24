//! Une image posée au bord de l'écran : fenêtre au-dessus des autres, jamais active, que la souris traverse.
//!
//! Windows garde l'image et la compose lui-même : rien n'est dessiné tant qu'elle ne change pas, et Azuria n'utilise ni
//! carte graphique ni mémoire d'écran pour elle, seulement la surface de l'image.

use crate::{desktop, windows::is_taskbar};
use windows::Win32::Foundation::{
    COLORREF, ERROR_INVALID_PARAMETER, ERROR_INVALID_WINDOW_HANDLE, HWND, POINT, RECT, SIZE,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GW_HWNDPREV, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowRect,
    HWND_TOPMOST, IsWindowVisible, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetWindowPos, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{Error, Result, w};

/// La fenêtre vit tant que la valeur vit. À créer et à détruire sur le fil de [`desktop::run`].
#[derive(Debug)]
pub struct Overlay {
    window: HWND,
    place: (i32, i32, i32, i32),
}

impl Overlay {
    /// Fenêtre encore cachée, en pixels du bureau (gauche, haut, droite, bas). `pixels` : 0xAARRGGBB prémultiplié.
    pub fn new(place: (i32, i32, i32, i32), pixels: &[u32]) -> Result<Overlay> {
        let (left, top, right, bottom) = place;
        let (width, height) = (right - left, bottom - top);
        if width <= 0 || height <= 0 || pixels.len() != width as usize * height as usize {
            return Err(Error::from(ERROR_INVALID_PARAMETER));
        }
        let class = desktop::class()?;
        // Couche et transparence à la souris ensemble : les clics vont à la fenêtre du dessous, même d'un autre programme.
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        // SAFETY: classe enregistrée par `desktop::class`, aucune donnée passée à la fenêtre.
        let window = unsafe {
            CreateWindowExW(style, class, w!("Azuria"), WS_POPUP, left, top, width, height, None, None, None, None)
        }?;
        let overlay = Overlay { window, place }; // détruite si la suite échoue
        overlay.fill(width, height, pixels)?;
        Ok(overlay)
    }

    fn fill(&self, width: i32, height: i32, pixels: &[u32]) -> Result<()> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // première ligne en haut
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` décrit une image de width × height pixels de 32 bits, soit `pixels.len()` valeurs (vérifié par
        // `new`) : la copie tient dans `bits`. L'image est retirée du contexte avant d'être détruite.
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u32>(), pixels.len());
            let memory = CreateCompatibleDC(None);
            let before = SelectObject(memory, bitmap.into());
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let (at, size) = (POINT { x: self.place.0, y: self.place.1 }, SIZE { cx: width, cy: height });
            let origin = POINT::default();
            let done = UpdateLayeredWindow(
                self.window,
                None,
                Some(&at),
                Some(&size),
                Some(memory),
                Some(&origin),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(memory, before);
            let _ = DeleteDC(memory);
            let _ = DeleteObject(bitmap.into());
            done
        }
    }

    /// Où la fenêtre se trouve vraiment, selon Windows.
    pub fn place(&self) -> Result<(i32, i32, i32, i32)> {
        let mut r = RECT::default();
        // SAFETY: fenêtre à nous, rectangle à nous.
        unsafe { GetWindowRect(self.window, &mut r) }?;
        Ok((r.left, r.top, r.right, r.bottom))
    }

    /// Identité de la fenêtre pour Windows.
    pub fn id(&self) -> isize {
        self.window.0 as isize
    }

    /// La fenêtre est-elle montrée ?
    pub fn visible(&self) -> bool {
        // SAFETY: lecture d'état d'une fenêtre à nous.
        unsafe { IsWindowVisible(self.window) }.as_bool()
    }

    /// Montre ou cache la fenêtre, et la remet à sa place : Windows déplace les fenêtres quand un écran part.
    pub fn show(&self, visible: bool) -> Result<()> {
        let (left, top, right, bottom) = self.place;
        let flags = if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW } | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // SAFETY: fenêtre à nous, vivante.
        unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), left, top, right - left, bottom - top, flags) }
    }

    /// Repasse devant la barre des tâches si elle est venue devant (touche Windows, clic sur elle). Juste devant elle, pas
    /// tout en haut : un menu ouvert reste au-dessus.
    pub fn stay_above_taskbar(&self) -> Result<()> {
        // La fenêtre qui sert de repère peut disparaître avant l'appel : une seconde lecture en trouve une autre.
        match self.pass_taskbar() {
            Err(error) if error.code() == ERROR_INVALID_WINDOW_HANDLE.to_hresult() => self.pass_taskbar(),
            done => done,
        }
    }

    fn pass_taskbar(&self) -> Result<()> {
        let above = |window| {
            // SAFETY: lecture d'état ; rien au-dessus, ou fenêtre disparue : erreur.
            unsafe { GetWindow(window, GW_HWNDPREV) }.ok()
        };
        // L'ordre peut changer pendant la lecture : elle est bornée.
        let over = std::iter::successors(above(self.window), |window| above(*window)).take(1000);
        let Some(taskbar) = over.filter(|window| is_taskbar(*window)).last() else { return Ok(()) };
        // Derrière une fenêtre ordinaire, l'image cesserait d'être au-dessus des autres.
        let topmost = |window: &HWND| {
            // SAFETY: lecture d'état ; une fenêtre disparue donne 0.
            unsafe { GetWindowLongPtrW(*window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
        };
        let behind = above(taskbar).filter(topmost).unwrap_or(HWND_TOPMOST);
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        // SAFETY: fenêtre à nous, vivante ; elle passe derrière celle qui précède la barre, donc devant la barre.
        unsafe { SetWindowPos(self.window, Some(behind), 0, 0, 0, 0, flags) }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: fenêtre à nous, détruite une seule fois.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, PLACE};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsWindow, SendMessageW, WM_CLOSE, WindowFromPoint,
    };

    #[test]
    fn the_image_is_in_place_never_active_and_lets_the_mouse_through() {
        let overlay = Overlay::new((0, 0, 40, 4), &[0xFF20_262E; 160]).unwrap();
        let window = overlay.window;
        // SAFETY: lectures d'état d'une fenêtre à nous.
        unsafe {
            assert!(!overlay.visible(), "cachée à la création");
            overlay.show(true).unwrap();
            assert!(overlay.visible());
            assert_eq!(overlay.place().unwrap(), (0, 0, 40, 4));
            // Les deux styles ensemble font traverser la souris. `WindowFromPoint` seul ne prouve rien si une autre fenêtre
            // passe devant (session verrouillée, par exemple).
            let (style, through) = (GetWindowLongPtrW(window, GWL_EXSTYLE) as u32, WS_EX_LAYERED | WS_EX_TRANSPARENT);
            assert_eq!(style & through.0, through.0, "la souris traverse");
            assert_ne!(WindowFromPoint(POINT { x: 20, y: 2 }), window, "la souris traverse");
            assert_ne!(GetForegroundWindow(), window);
            SendMessageW(window, WM_CLOSE, None, None);
            assert!(overlay.visible(), "seul Azuria la retire");
            overlay.show(false).unwrap();
            assert!(!overlay.visible());
            drop(overlay);
            assert!(!IsWindow(Some(window)).as_bool());
        }
    }

    #[test]
    fn the_image_returns_above_the_taskbar_but_under_an_open_menu() {
        // Du haut vers le bas, qui est devant ?
        let in_front = |a: HWND, b: HWND| {
            // SAFETY: lectures d'état.
            std::iter::successors(Some(b), |w| unsafe { GetWindow(*w, GW_HWNDPREV) }.ok()).take(1000).any(|w| w == a)
        };
        let overlay = Overlay::new((PLACE.0, PLACE.1, PLACE.0 + 40, PLACE.1 + 4), &[0; 160]).unwrap();
        overlay.show(true).unwrap();
        // Pas le nom de la barre principale : d'autres programmes la cherchent, ils trouveraient celle-ci.
        let taskbar = testing::window(testing::shell_class(w!("Shell_SecondaryTrayWnd")));
        testing::to_the_top(taskbar);
        let menu = testing::window(w!("STATIC"));
        testing::to_the_top(menu);
        assert!(in_front(menu, taskbar) && in_front(taskbar, overlay.window), "la barre est venue devant");
        overlay.stay_above_taskbar().unwrap();
        assert!(in_front(overlay.window, taskbar), "l'image repasse devant la barre");
        assert!(in_front(menu, overlay.window), "le menu ouvert reste au-dessus");
        for window in [menu, taskbar] {
            // SAFETY: fenêtre de ce fil, détruite une seule fois.
            unsafe { DestroyWindow(window) }.unwrap();
        }
    }

    #[test]
    fn an_image_of_the_wrong_size_is_refused() {
        assert!(Overlay::new((0, 0, 40, 4), &[0; 159]).is_err());
        assert!(Overlay::new((0, 0, 0, 4), &[]).is_err());
    }
}
