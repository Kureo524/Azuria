//! Cadre de chaque écran : fenêtre sans tampon, DirectComposition + Direct2D, surface virtuelle dont seules les bandes
//! du bord sont allouées (technique du spike S1-a). La région limite les clics à la bande.

use crate::monitors::Monitor;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
use windows_numerics::Matrix3x2;

/// Périphériques partagés : une seule pile D3D11 + D2D + DirectComposition par processus.
pub struct Gpu {
    pub d3d: ID3D11Device,
    pub d2d_factory: ID2D1Factory1,
    pub d2d_device: ID2D1Device,
    pub dcomp: IDCompositionDesktopDevice,
}

impl Gpu {
    pub fn new() -> Result<Self> {
        // SAFETY: appels COM de création ; chaque objet rendu est compté par windows-rs, les pointeurs de sortie sont locaux.
        unsafe {
            let mut device = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let d3d: ID3D11Device = device.ok_or_else(|| Error::new(E_FAIL, "D3D11"))?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            let d2d_factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device = d2d_factory.CreateDevice(&dxgi)?;
            let dcomp: IDCompositionDesktopDevice = DCompositionCreateDevice2(&d2d_device)?;
            Ok(Self { d3d, d2d_factory, d2d_device, dcomp })
        }
    }
}

pub fn color(hex: &str, alpha: f32) -> D2D1_COLOR_F {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    D2D1_COLOR_F {
        r: ((v >> 16) & 0xff) as f32 / 255.0,
        g: ((v >> 8) & 0xff) as f32 / 255.0,
        b: (v & 0xff) as f32 / 255.0,
        a: alpha,
    }
}

pub struct Frames {
    hwnds: Vec<HWND>,
    _keep: Vec<(IDCompositionTarget, IDCompositionVisual2, IDCompositionVirtualSurface)>,
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: appelée par Windows avec ses propres arguments, transmis tels quels.
    unsafe {
        if msg == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

impl Frames {
    pub fn new(gpu: &Gpu, monitors: &[Monitor], thickness: f32, inner_radius: f32, fill: D2D1_COLOR_F) -> Result<Self> {
        // SAFETY: fenêtres, régions et surfaces créées ici et gardées par `Self`. Une région acceptée par SetWindowRgn
        // appartient à Windows ; refusée, elle est détruite. BeginDraw et EndDraw vont par paire dans le même fil.
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = w!("AzuriaS1bFrame");
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc_),
                hInstance: instance.into(),
                lpszClassName: class,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            };
            RegisterClassExW(&wc);
            let mut hwnds = Vec::new();
            let mut keep = Vec::new();
            for m in monitors {
                let (w, h) = (m.rect.right - m.rect.left, m.rect.bottom - m.rect.top);
                let hwnd = CreateWindowExW(
                    WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    class,
                    w!("Azuria S1-b frame"),
                    WS_POPUP,
                    m.rect.left,
                    m.rect.top,
                    w,
                    h,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                )?;
                let band = (thickness * m.scale).round() as i32;
                let r2 = (inner_radius * m.scale * 2.0).round() as i32;
                let ring = CreateRectRgn(0, 0, w, h);
                let hole = CreateRoundRectRgn(band, band, w - band + 1, h - band + 1, r2, r2);
                if ring.is_invalid() || hole.is_invalid() {
                    return Err(Error::from_thread());
                }
                CombineRgn(Some(ring), Some(ring), Some(hole), RGN_DIFF);
                let _ = DeleteObject(hole.into());
                if SetWindowRgn(hwnd, Some(ring), false) == 0 {
                    let _ = DeleteObject(ring.into());
                    return Err(Error::new(E_FAIL, "région du cadre"));
                }
                let target = gpu.dcomp.CreateTargetForHwnd(hwnd, true)?;
                let visual: IDCompositionVisual2 = gpu.dcomp.CreateVisual()?;
                let surface = gpu.dcomp.CreateVirtualSurface(
                    w as u32,
                    h as u32,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )?;
                let t = thickness * m.scale;
                let r = inner_radius * m.scale;
                let outer = gpu.d2d_factory.CreateRectangleGeometry(&D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: w as f32,
                    bottom: h as f32,
                })?;
                let inner = gpu.d2d_factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: t, top: t, right: w as f32 - t, bottom: h as f32 - t },
                    radiusX: r,
                    radiusY: r,
                })?;
                let group = gpu.d2d_factory.CreateGeometryGroup(
                    D2D1_FILL_MODE_ALTERNATE,
                    &[Some(outer.cast::<ID2D1Geometry>()?), Some(inner.cast::<ID2D1Geometry>()?)],
                )?;
                let strip = ((thickness + inner_radius) * m.scale).ceil() as i32 + 2;
                for rc in [
                    RECT { left: 0, top: 0, right: w, bottom: strip },
                    RECT { left: 0, top: h - strip, right: w, bottom: h },
                    RECT { left: 0, top: strip, right: strip, bottom: h - strip },
                    RECT { left: w - strip, top: strip, right: w, bottom: h - strip },
                ] {
                    let mut off = POINT::default();
                    let ctx: ID2D1DeviceContext = surface.BeginDraw(Some(&rc), &mut off)?;
                    ctx.SetTransform(&Matrix3x2::translation((off.x - rc.left) as f32, (off.y - rc.top) as f32));
                    ctx.Clear(Some(&D2D1_COLOR_F::default()));
                    let brush = ctx.CreateSolidColorBrush(&fill, None)?;
                    ctx.FillGeometry(&group, &brush, None);
                    surface.EndDraw()?;
                }
                visual.SetContent(&surface)?;
                target.SetRoot(&visual)?;
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                hwnds.push(hwnd);
                keep.push((target, visual, surface));
            }
            gpu.dcomp.Commit()?;
            Ok(Self { hwnds, _keep: keep })
        }
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        for h in &self.hwnds {
            // SAFETY: fenêtre créée par `new`, détruite une seule fois, dans le fil qui possède `self`.
            unsafe {
                let _ = DestroyWindow(*h);
            }
        }
    }
}

/// Région d'une fenêtre à partir de rectangles en pixels physiques du repère de la fenêtre. Liste vide : rien ne
/// capte les clics.
pub fn set_region(hwnd: HWND, rects: &[RECT]) -> Result<()> {
    // SAFETY: mêmes règles de propriété des régions que dans `Frames::new` ; un HWND périmé donne une erreur.
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        if region.is_invalid() {
            return Err(Error::from_thread());
        }
        for r in rects {
            let part = CreateRectRgn(r.left, r.top, r.right, r.bottom);
            if part.is_invalid() {
                let _ = DeleteObject(region.into());
                return Err(Error::from_thread());
            }
            CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
        }
        if SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
            return Err(Error::new(E_FAIL, "SetWindowRgn"));
        }
        Ok(())
    }
}
