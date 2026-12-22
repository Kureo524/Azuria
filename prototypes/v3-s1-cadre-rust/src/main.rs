//! Spike S1 (Azuria V3, M0) : cadre organique en Rust natif.
//!
//! Ce que le banc mesure, sans rien modifier au système :
//! - un cadre fin par écran, dessiné par DirectComposition + Direct2D dans une surface virtuelle
//!   (seules les bandes du bord sont allouées, pas un tampon plein écran) ;
//! - un tiroir attaché au bord gauche, d'un seul tracé avec congés concaves, animé par un ressort ;
//! - le hit-testing : les clics passent partout sauf sur la bande du cadre et le tiroir (région de fenêtre) ;
//! - la mémoire privée, la mémoire vidéo et le CPU au repos, et l'intervalle entre images pendant l'animation.
//!
//! Le banc se ferme seul. Résultats sur la sortie standard, en JSON.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
use windows_numerics::Matrix3x2;

// Jetons DS-01 (DESIGN_TOKENS.json), en DIP.
const FRAME_THICKNESS: f32 = 6.0;
const FRAME_INNER_RADIUS: f32 = 16.0;
const DRAWER_WIDTH: f32 = 320.0;
const IDLE_SECONDS: u64 = 120;
const DRAWER_HEIGHT: f32 = 360.0;
const DRAWER_RADIUS: f32 = 12.0;
const JUNCTION_RADIUS: f32 = 12.0;
// obsidian #14181E, opaque (matière M01 « mat »).
const SURFACE: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0x14 as f32 / 255.0,
    g: 0x18 as f32 / 255.0,
    b: 0x1E as f32 / 255.0,
    a: 1.0,
};
// accent primary #9DB6CC, pour le reflet de bord (très faible).
const EDGE_LIGHT: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0x9D as f32 / 255.0,
    g: 0xB6 as f32 / 255.0,
    b: 0xCC as f32 / 255.0,
    a: 0.22,
};

struct Gpu {
    d2d_factory: ID2D1Factory1,
    dcomp: IDCompositionDesktopDevice,
    adapter: IDXGIAdapter3,
}

struct Screen {
    /// Sortie DXGI de cet écran : le rythme d'animation suit **son** balayage, pas celui de l'écran le plus rapide.
    output: IDXGIOutput,
    hwnd: HWND,
    rect: RECT,
    scale: f32,
    refresh_hz: u32,
    _target: IDCompositionTarget,
    _root: IDCompositionVisual2,
    drawer_surface: IDCompositionSurface,
    drawer_size: (u32, u32),
}

fn main() -> Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
    }
    let t_start = Instant::now();
    let gpu = unsafe { create_gpu()? };
    let class = unsafe { register_class()? };
    let monitors = enum_monitors();
    let mut screens = Vec::new();
    for (hmon, rect) in &monitors {
        screens.push(unsafe { create_screen(&gpu, class, *hmon, *rect)? });
    }
    unsafe { gpu.dcomp.Commit()? };
    unsafe { DwmFlush().ok() };
    let first_frame_ms = t_start.elapsed().as_secs_f64() * 1000.0;

    pump_for(Duration::from_millis(1500));
    let mem_init = memory_mb()?;
    let hit_closed = hit_tests(&screens, false);

    // Animation : 5 ouvertures + fermetures du tiroir sur chaque écran.
    let mut anim = Vec::new();
    for s in &screens {
        let mut intervals = Vec::new();
        for _ in 0..5 {
            intervals.extend(unsafe { animate(&gpu, s, 0.0, 1.0)? });
            pump_for(Duration::from_millis(150));
            intervals.extend(unsafe { animate(&gpu, s, 1.0, 0.0)? });
            pump_for(Duration::from_millis(150));
        }
        anim.push(stats(s, &intervals));
    }
    let mem_after_anim = memory_mb()?;
    // Tiroir de l'écran principal ouvert pendant le repos ; celui de l'autre écran reste fermé.
    unsafe { animate(&gpu, &screens[0], 0.0, 1.0)? };
    let hit_open = hit_tests(&screens[..1], true);

    // Repos : 120 s sans aucune image. CPU brut, durée réelle et nombre de processeurs publiés.
    pump_for(Duration::from_millis(1000));
    let (cpu0, wall0) = (cpu_time_100ns()?, Instant::now());
    idle_for(Duration::from_secs(IDLE_SECONDS))?;
    let cpu_ms = (cpu_time_100ns()? - cpu0) as f64 / 10_000.0;
    let wall_ms = wall0.elapsed().as_secs_f64() * 1000.0;
    let cpus = num_cpus()?;
    let (private_mb, ws_mb) = memory_mb()?;
    let video = unsafe { video_memory(&gpu.adapter)? };

    let screens_json: Vec<String> = screens
        .iter()
        .map(|s| {
            format!(
                "{{\"rect\":[{},{},{},{}],\"scale\":{},\"refresh_hz\":{}}}",
                s.rect.left, s.rect.top, s.rect.right, s.rect.bottom, s.scale, s.refresh_hz
            )
        })
        .collect();
    println!(
        "{{\"commit\":\"{}\",\"screens\":[{}],\"init_to_first_commit_ms\":{:.1},\"hit_tests_drawers_closed\":{},\"hit_tests_drawer_open\":{},\"animation\":[{}],\"idle\":{{\"wall_ms\":{:.0},\"cpu_ms\":{:.2},\"logical_cpus\":{},\"cpu_percent_total\":{:.4},\"cpu_percent_one_core\":{:.4}}},\"memory_mib\":{{\"private_after_init\":{:.1},\"private_after_animations\":{:.1},\"private_end\":{:.1},\"working_set_init\":{:.1},\"working_set_end\":{:.1}}},\"video\":{}}}",
        option_env!("S1_COMMIT").unwrap_or("inconnu"),
        screens_json.join(","),
        first_frame_ms,
        hit_closed,
        hit_open,
        anim.join(","),
        wall_ms,
        cpu_ms,
        cpus,
        cpu_ms / wall_ms / cpus as f64 * 100.0,
        cpu_ms / wall_ms * 100.0,
        mem_init.0,
        mem_after_anim.0,
        private_mb,
        mem_init.1,
        ws_mb,
        video
    );
    for s in &screens {
        unsafe { DestroyWindow(s.hwnd).ok() };
    }
    Ok(())
}

unsafe fn create_gpu() -> Result<Gpu> {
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
        let device: ID3D11Device = device.unwrap();
        let dxgi: IDXGIDevice = device.cast()?;
        let adapter: IDXGIAdapter3 = dxgi.GetAdapter()?.cast()?;
        let d2d_factory: ID2D1Factory1 =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let d2d_device = d2d_factory.CreateDevice(&dxgi)?;
        let dcomp: IDCompositionDesktopDevice = DCompositionCreateDevice2(&d2d_device)?;
        Ok(Gpu {
            d2d_factory,
            dcomp,
            adapter,
        })
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn register_class() -> Result<PCWSTR> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let name = w!("AzuriaSpikeS1Frame");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: name,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        Ok(name)
    }
}

fn enum_monitors() -> Vec<(HMONITOR, RECT)> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, r: *mut RECT, data: LPARAM) -> BOOL {
        unsafe {
            let v = &mut *(data.0 as *mut Vec<(HMONITOR, RECT)>);
            v.push((h, *r));
        }
        true.into()
    }
    let mut v: Vec<(HMONITOR, RECT)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    // Écran principal d'abord (celui qui contient (0,0)).
    v.sort_by_key(|(_, r)| !(r.left <= 0 && r.top <= 0 && r.right > 0 && r.bottom > 0));
    v
}

unsafe fn monitor_info(hmon: HMONITOR) -> Result<(f32, u32)> {
    unsafe {
        let (mut dx, mut dy) = (0u32, 0u32);
        GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy)?;
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        GetMonitorInfoW(hmon, &mut mi as *mut _ as *mut MONITORINFO).ok()?;
        let mut dm = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        EnumDisplaySettingsW(PCWSTR(mi.szDevice.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm).ok()?;
        if dx == 0 || dm.dmDisplayFrequency <= 1 {
            return Err(Error::new(
                E_FAIL,
                "DPI ou fréquence de l'écran indisponible",
            ));
        }
        Ok((dx as f32 / 96.0, dm.dmDisplayFrequency))
    }
}

unsafe fn create_screen(gpu: &Gpu, class: PCWSTR, hmon: HMONITOR, rect: RECT) -> Result<Screen> {
    unsafe {
        let (scale, refresh_hz) = monitor_info(hmon)?;
        let output = output_for(hmon)?;
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Azuria spike S1"),
            WS_POPUP,
            rect.left,
            rect.top,
            w,
            h,
            None,
            None,
            None,
            None,
        )?;

        let target = gpu.dcomp.CreateTargetForHwnd(hwnd, true)?;
        let root: IDCompositionVisual2 = gpu.dcomp.CreateVisual()?;

        // Cadre : surface virtuelle de la taille de l'écran, dont on ne remplit que les bandes du bord.
        let frame_visual: IDCompositionVisual2 = gpu.dcomp.CreateVisual()?;
        let frame_surface = gpu.dcomp.CreateVirtualSurface(
            w as u32,
            h as u32,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        draw_frame(gpu, &frame_surface, w, h, scale)?;
        frame_visual.SetContent(&frame_surface)?;
        root.AddVisual(&frame_visual, true, None)?;

        // Tiroir : petite surface à sa taille maximale, redessinée seulement pendant l'animation.
        let margin = 4.0;
        let ds_w = ((FRAME_THICKNESS + DRAWER_WIDTH + margin) * scale).ceil() as u32;
        let ds_h = ((DRAWER_HEIGHT + 2.0 * JUNCTION_RADIUS + 2.0 * margin) * scale).ceil() as u32;
        let drawer_origin_y = ((h as f32 - ds_h as f32) / 2.0).round();
        let drawer_visual: IDCompositionVisual2 = gpu.dcomp.CreateVisual()?;
        let drawer_surface = gpu.dcomp.CreateSurface(
            ds_w,
            ds_h,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        drawer_visual.SetContent(&drawer_surface)?;
        drawer_visual.SetOffsetY2(drawer_origin_y)?;
        root.AddVisual(&drawer_visual, true, None)?;
        target.SetRoot(&root)?;

        let screen = Screen {
            hwnd,
            rect,
            scale,
            refresh_hz,
            output,
            _target: target,
            _root: root,
            drawer_surface,
            drawer_size: (ds_w, ds_h),
        };
        draw_drawer(gpu, &screen, 0.0)?;
        set_region(&screen, false)?;
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Ok(screen)
    }
}

/// Région de la fenêtre = bande du cadre, plus l'emprise du tiroir **seulement s'il est ouvert ou s'ouvre**.
/// Tout le reste laisse passer les clics. Appelée au début d'une ouverture et à la fin d'une fermeture, jamais
/// à chaque image.
unsafe fn set_region(s: &Screen, drawer_open: bool) -> Result<()> {
    unsafe {
        let (w, h) = (s.rect.right - s.rect.left, s.rect.bottom - s.rect.top);
        let scale = s.scale;
        let check = |r: HRGN| {
            if r.is_invalid() {
                Err(Error::from_thread())
            } else {
                Ok(r)
            }
        };
        let band = (FRAME_THICKNESS * scale).round() as i32;
        let ring = check(CreateRectRgn(0, 0, w, h))?;
        let free = |r: HRGN| {
            let _ = DeleteObject(r.into());
        };
        let inner_r = (FRAME_INNER_RADIUS * scale * 2.0).round() as i32;
        let hole = check(CreateRoundRectRgn(
            band,
            band,
            w - band + 1,
            h - band + 1,
            inner_r,
            inner_r,
        ))
        .inspect_err(|_| free(ring))?;
        let mut ok = CombineRgn(Some(ring), Some(ring), Some(hole), RGN_DIFF) != RGN_ERROR;
        let _ = DeleteObject(hole.into());
        if drawer_open {
            let dw = ((FRAME_THICKNESS + DRAWER_WIDTH) * scale).ceil() as i32;
            let dh = (DRAWER_HEIGHT * scale).ceil() as i32;
            let dtop = (h - dh) / 2;
            let fj = (JUNCTION_RADIUS * scale).ceil() as i32;
            let drawer = check(CreateRectRgn(0, dtop - fj, dw, dtop + dh + fj))
                .inspect_err(|_| free(ring))?;
            ok &= CombineRgn(Some(ring), Some(ring), Some(drawer), RGN_OR) != RGN_ERROR;
            let _ = DeleteObject(drawer.into());
        }
        // Après un SetWindowRgn réussi, la région appartient au système ; sinon, on la libère.
        if !ok || SetWindowRgn(s.hwnd, Some(ring), true) == 0 {
            free(ring);
            return Err(Error::new(E_FAIL, "région de fenêtre refusée"));
        }
        Ok(())
    }
}

/// Cherche, parmi toutes les cartes graphiques, la sortie DXGI qui affiche cet écran.
fn output_for(hmon: HMONITOR) -> Result<IDXGIOutput> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                if output.GetDesc()?.Monitor == hmon {
                    return Ok(output);
                }
                o += 1;
            }
            a += 1;
        }
        Err(Error::new(E_FAIL, "aucune sortie DXGI pour cet écran"))
    }
}

/// Dessine les quatre bandes du cadre : rectangle de l'écran moins un rectangle arrondi intérieur.
unsafe fn draw_frame(
    gpu: &Gpu,
    surface: &IDCompositionVirtualSurface,
    w: i32,
    h: i32,
    scale: f32,
) -> Result<()> {
    unsafe {
        let strip = ((FRAME_THICKNESS + FRAME_INNER_RADIUS) * scale).ceil() as i32 + 2;
        let outer = gpu.d2d_factory.CreateRectangleGeometry(&D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: w as f32,
            bottom: h as f32,
        })?;
        let t = FRAME_THICKNESS * scale;
        let r = FRAME_INNER_RADIUS * scale;
        let inner = gpu
            .d2d_factory
            .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: t,
                    top: t,
                    right: w as f32 - t,
                    bottom: h as f32 - t,
                },
                radiusX: r,
                radiusY: r,
            })?;
        let ring = gpu.d2d_factory.CreateGeometryGroup(
            D2D1_FILL_MODE_ALTERNATE,
            &[
                Some(outer.cast::<ID2D1Geometry>()?),
                Some(inner.cast::<ID2D1Geometry>()?),
            ],
        )?;
        let strips = [
            RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: strip,
            },
            RECT {
                left: 0,
                top: h - strip,
                right: w,
                bottom: h,
            },
            RECT {
                left: 0,
                top: strip,
                right: strip,
                bottom: h - strip,
            },
            RECT {
                left: w - strip,
                top: strip,
                right: w,
                bottom: h - strip,
            },
        ];
        for rc in strips {
            let mut offset = POINT::default();
            let ctx: ID2D1DeviceContext = surface.BeginDraw(Some(&rc), &mut offset)?;
            ctx.SetTransform(&Matrix3x2::translation(
                (offset.x - rc.left) as f32,
                (offset.y - rc.top) as f32,
            ));
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let brush = ctx.CreateSolidColorBrush(&SURFACE, None)?;
            ctx.FillGeometry(&ring, &brush, None);
            surface.EndDraw()?;
        }
        Ok(())
    }
}

/// Tracé unique du tiroir gauche : il part de la bande du cadre, congé concave, coins convexes, congé concave.
unsafe fn drawer_path(gpu: &Gpu, s: &Screen, progress: f32) -> Result<Option<ID2D1PathGeometry1>> {
    unsafe {
        let k = s.scale;
        let t = FRAME_THICKNESS * k;
        let w = (DRAWER_WIDTH * progress).max(0.0) * k;
        if w < 0.5 {
            return Ok(None);
        }
        let hh = DRAWER_HEIGHT * k;
        let top = (s.drawer_size.1 as f32 - hh) / 2.0;
        let bottom = top + hh;
        let f = (JUNCTION_RADIUS * k).min(w / 2.0);
        let r = (DRAWER_RADIUS * k).min(w / 2.0);
        let x = t + w;
        let path = gpu.d2d_factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        let p = |x: f32, y: f32| windows_numerics::Vector2 { x, y };
        let arc = |end, radius: f32, dir| D2D1_ARC_SEGMENT {
            point: end,
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: dir,
            arcSize: D2D1_ARC_SIZE_SMALL,
        };
        sink.BeginFigure(p(0.0, top - f), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(p(t, top - f));
        sink.AddArc(&arc(
            p(t + f, top),
            f,
            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
        ));
        sink.AddLine(p(x - r, top));
        sink.AddArc(&arc(p(x, top + r), r, D2D1_SWEEP_DIRECTION_CLOCKWISE));
        sink.AddLine(p(x, bottom - r));
        sink.AddArc(&arc(p(x - r, bottom), r, D2D1_SWEEP_DIRECTION_CLOCKWISE));
        sink.AddLine(p(t + f, bottom));
        sink.AddArc(&arc(
            p(t, bottom + f),
            f,
            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
        ));
        sink.AddLine(p(0.0, bottom + f));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(Some(path))
    }
}

unsafe fn draw_drawer(gpu: &Gpu, s: &Screen, progress: f32) -> Result<()> {
    unsafe {
        let mut offset = POINT::default();
        let ctx: ID2D1DeviceContext = s.drawer_surface.BeginDraw(None, &mut offset)?;
        ctx.SetTransform(&Matrix3x2::translation(offset.x as f32, offset.y as f32));
        ctx.Clear(Some(&D2D1_COLOR_F::default()));
        if let Some(path) = drawer_path(gpu, s, progress)? {
            let brush = ctx.CreateSolidColorBrush(&SURFACE, None)?;
            ctx.FillGeometry(&path, &brush, None);
            // Reflet de bord : un trait d'un pixel, sur la seule arête extérieure, qui s'éteint vers les coins.
            let k = s.scale;
            let hh = DRAWER_HEIGHT * k;
            let top = (s.drawer_size.1 as f32 - hh) / 2.0;
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F {
                        a: 0.0,
                        ..EDGE_LIGHT
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 0.35,
                    color: EDGE_LIGHT,
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F {
                        a: 0.0,
                        ..EDGE_LIGHT
                    },
                },
            ];
            let coll = ctx.CreateGradientStopCollection(
                &stops,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_BUFFER_PRECISION_8BPC_UNORM,
                D2D1_EXTEND_MODE_CLAMP,
                D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
            )?;
            let x = (FRAME_THICKNESS + DRAWER_WIDTH * progress) * k;
            let lin = ctx.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: windows_numerics::Vector2 { x, y: top },
                    endPoint: windows_numerics::Vector2 { x, y: top + hh },
                },
                None,
                &coll,
            )?;
            ctx.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: x - 2.0 * k,
                    top,
                    right: x + 2.0 * k,
                    bottom: top + hh,
                },
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
            ctx.DrawGeometry(&path, &lin, 1.0, None);
            ctx.PopAxisAlignedClip();
        }
        s.drawer_surface.EndDraw()?;
        Ok(())
    }
}

/// Ressort critique amorti (M3 « spatial », raideur 700) : position en fonction du temps.
fn spring(t: f32) -> f32 {
    let omega = 700f32.sqrt(); // ζ = 1
    1.0 - (1.0 + omega * t) * (-omega * t).exp()
}

/// Anime le tiroir de `from` à `to`, une image par composition DWM. Renvoie les intervalles (ms).
unsafe fn animate(gpu: &Gpu, s: &Screen, from: f32, to: f32) -> Result<Vec<f64>> {
    unsafe {
        if to > from {
            set_region(s, true)?;
        }
        let mut intervals = Vec::new();
        let start = Instant::now();
        let mut last = qpc_ms();
        loop {
            let t = start.elapsed().as_secs_f32();
            let k = spring(t);
            let progress = from + (to - from) * k;
            draw_drawer(gpu, s, progress)?;
            gpu.dcomp.Commit()?;
            // Un dessin par balayage de l'écran du tiroir (avant : DwmFlush, cadencé par l'écran à 144 Hz).
            s.output.WaitForVBlank()?;
            let now = qpc_ms();
            intervals.push(now - last);
            last = now;
            if (1.0 - k) < 0.002 {
                break;
            }
        }
        draw_drawer(gpu, s, to)?;
        gpu.dcomp.Commit()?;
        if to < from {
            set_region(s, false)?;
        }
        intervals.remove(0);
        Ok(intervals)
    }
}

fn stats(s: &Screen, v: &[f64]) -> String {
    let mut v = v.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |p: f64| v[((v.len() as f64 - 1.0) * p).round() as usize];
    let budget = 1000.0 / s.refresh_hz as f64;
    let late = v.iter().filter(|x| **x > budget * 1.5).count();
    format!(
        "{{\"screen_hz\":{},\"loop_intervals\":{},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"p99_ms\":{:.2},\"max_ms\":{:.2},\"over_1_5x_budget\":{}}}",
        s.refresh_hz,
        v.len(),
        q(0.5),
        q(0.95),
        q(0.99),
        v[v.len() - 1],
        late
    )
}

/// Vérifie la région par `WindowFromPoint` (même test que la souris : région et WS_EX_TRANSPARENT).
/// Attendu : la bande du cadre est à nous ; le centre de l'écran laisse passer ; la zone du tiroir est à nous
/// seulement s'il est ouvert. Chaque point rapporte `true` quand le résultat est celui attendu.
fn hit_tests(screens: &[Screen], drawer_open: bool) -> String {
    let mut out = Vec::new();
    for s in screens {
        let r = s.rect;
        let k = s.scale;
        let cy = (r.top + r.bottom) / 2;
        let ours = |x: i32, y: i32| unsafe { WindowFromPoint(POINT { x, y }) == s.hwnd };
        let edge = (FRAME_THICKNESS * k / 2.0) as i32;
        let in_drawer = r.left + ((FRAME_THICKNESS + DRAWER_WIDTH / 2.0) * k) as i32;
        let corner = ((FRAME_THICKNESS + 2.0) * k) as i32 + 1;
        out.push(format!(
            "{{\"edge_top_is_frame\":{},\"edge_right_is_frame\":{},\"inner_corner_is_frame\":{},\"center_passes_through\":{},\"drawer_zone_as_expected\":{}}}",
            ours((r.left + r.right) / 2, r.top + edge),
            ours(r.right - 1 - edge, cy),
            ours(r.right - corner, r.bottom - corner),
            !ours((r.left + r.right) / 2, cy),
            ours(in_drawer, cy) == drawer_open,
        ));
    }
    format!("[{}]", out.join(","))
}

fn pump_for(d: Duration) {
    let end = Instant::now() + d;
    unsafe {
        let mut msg = MSG::default();
        while Instant::now() < end {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Repos réel : le fil dort dans GetMessage, réveillé une seule fois par le minuteur de fin.
fn idle_for(d: Duration) -> Result<()> {
    unsafe {
        let id = SetTimer(None, 0, d.as_millis() as u32, None);
        if id == 0 {
            return Err(Error::from_thread());
        }
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err(Error::from_thread()),
                0 => return Err(Error::new(E_ABORT, "WM_QUIT pendant la mesure au repos")),
                _ => {}
            }
            if msg.message == WM_TIMER && msg.wParam.0 == id {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = KillTimer(None, id);
        Ok(())
    }
}

fn qpc_ms() -> f64 {
    // QueryPerformanceCounter ne peut pas échouer depuis Windows XP ; on le vérifie quand même.
    unsafe {
        let (mut c, mut f) = (0i64, 0i64);
        QueryPerformanceCounter(&mut c).expect("QueryPerformanceCounter");
        QueryPerformanceFrequency(&mut f).expect("QueryPerformanceFrequency");
        c as f64 * 1000.0 / f as f64
    }
}

fn cpu_time_100ns() -> Result<u64> {
    unsafe {
        let (mut a, mut b, mut k, mut u) = Default::default();
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u)?;
        let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        Ok(f(k) + f(u))
    }
}

fn num_cpus() -> Result<usize> {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .map_err(|e| Error::new(E_FAIL, e.to_string()))
}

/// (mémoire privée engagée, working set), en Mio.
fn memory_mb() -> Result<(f64, f64)> {
    unsafe {
        let mut pmc = PROCESS_MEMORY_COUNTERS_EX::default();
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )?;
        Ok((
            pmc.PrivateUsage as f64 / 1048576.0,
            pmc.WorkingSetSize as f64 / 1048576.0,
        ))
    }
}

/// Adaptateur réellement utilisé et mémoire vidéo du processus (segments local et non local), en Mio.
unsafe fn video_memory(adapter: &IDXGIAdapter3) -> Result<String> {
    unsafe {
        let desc = adapter.GetDesc()?;
        let name = String::from_utf16_lossy(&desc.Description);
        let name = name.trim_end_matches('\0');
        let mut local = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        let mut nonlocal = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut local)?;
        adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut nonlocal)?;
        let mib = |v: u64| v as f64 / 1048576.0;
        Ok(format!(
            "{{\"adapter\":\"{}\",\"dedicated_mib\":{:.0},\"shared_mib\":{:.0},\"local_usage_mib\":{:.1},\"non_local_usage_mib\":{:.1}}}",
            name,
            mib(desc.DedicatedVideoMemory as u64),
            mib(desc.SharedSystemMemory as u64),
            mib(local.CurrentUsage),
            mib(nonlocal.CurrentUsage)
        ))
    }
}
