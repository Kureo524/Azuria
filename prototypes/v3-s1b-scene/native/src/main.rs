// Scène de référence S1-b, implémentation Rust native : DirectComposition + Direct2D + DirectWrite + WIC, sans boîte
// à outils. Mise en page, saisie, focus, survol, animations et UI Automation sont écrits à la main.
//
//   s1b-native.exe                       scène interactive : Ctrl+Alt+Espace ouvre ou ferme le launcher
//   s1b-native.exe --translucent         variante translucide (M02), sans flou
//   s1b-native.exe --bench sortie.json   rejoue le scénario du banc, écrit les mesures, puis quitte
//   s1b-native.exe --pose satellite      état figé pour une capture
#![windows_subsystem = "windows"]

mod uia;

use s1b_common::{bench, catalog::Catalog, frame, monitors, spring::Spring};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::UiaRootObjectId;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};

const SHARED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../shared");
// Géométrie DS-01 (DIP), identique à qml/Launcher.qml et ui/scene.slint.
const T: f32 = 6.0;
const F: f32 = 12.0;
const R: f32 = 12.0;
const PW: f32 = 560.0;
const GAP: f32 = 16.0;
const SW: f32 = 220.0;
const PAD: f32 = 12.0;
const ROW: f32 = 52.0;
const MAX_PANEL: f32 = PAD + 24.0 + 5.0 * ROW + 16.0 + 8.0 + 1.0 + 52.0 + PAD;
const WIN_W: f32 = 2.0 * F + PW + GAP + SW + 16.0;
const WIN_H: f32 = MAX_PANEL + T + 24.0;
const SAT_H: f32 = 14.0 + 32.0 + 17.0 + 4.0 * 36.0 + 8.0;
const ACTIONS: [&str; 4] = ["Ouvrir", "Exécuter en administrateur", "Ouvrir l'emplacement", "Retirer des favoris"];

struct Colors {
    surface: D2D1_COLOR_F,
    steel: D2D1_COLOR_F,
    text1: D2D1_COLOR_F,
    text2: D2D1_COLOR_F,
    text3: D2D1_COLOR_F,
    hover: D2D1_COLOR_F,
    selected: D2D1_COLOR_F,
    focus: D2D1_COLOR_F,
}

/// Valeur animée linéairement vers sa cible (survol 90 ms, sélection 120 ms).
#[derive(Clone, Copy, Default)]
struct Fade {
    v: f32,
    target: f32,
}
impl Fade {
    fn step(&mut self, dt: f32, ms: f32) -> bool {
        let d = dt * 1000.0 / ms;
        if (self.v - self.target).abs() <= d {
            self.v = self.target;
            false
        } else {
            self.v += d * (self.target - self.v).signum();
            true
        }
    }
}

struct App {
    hwnd: HWND,
    scale: f32,
    output: Option<IDXGIOutput>,
    refresh_hz: u32,
    gpu: frame::Gpu,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual2,
    surface: IDCompositionSurface,
    dwrite: IDWriteFactory5,
    fonts: IDWriteFontCollection1,
    icons: HashMap<String, ID2D1Bitmap1>,
    /// Formats DirectWrite (et signe d'ellipse) par (taille × 10, gras) : créés une fois.
    formats: RefCell<HashMap<(u32, bool), (IDWriteTextFormat, IDWriteInlineObject)>>,
    uia_key: String,
    high_surrogate: Option<u16>,
    icon_files: HashMap<String, String>,
    colors: Colors,
    motion_hover: f32,
    motion_selection: f32,
    translucent: bool,
    catalog: Catalog,
    monitors: Vec<monitors::Monitor>,
    // État
    query: String,
    caret: usize, // en caractères
    select_all: bool,
    caret_on: bool,
    filtered: Vec<usize>,
    current: usize,
    scroll: f32,
    is_open: bool,
    visible: bool,
    sat_index: Option<usize>,
    sat_entry: usize,
    sat_origin: (f32, f32),
    open: Spring,
    height: Spring,
    sat: Spring,
    hover_rows: Vec<Fade>,
    select_rows: Vec<Fade>,
    hover_actions: [Fade; 4],
    hover_commands: Fade,
    mouse: Option<(f32, f32)>,
    last_step: Option<Instant>,
    dirty: bool,
    bench: bool,
    recorder: bench::Recorder,
    script: Vec<(u64, String)>,
    script_at: usize,
    bench_out: Option<String>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn panel_h(n: usize) -> f32 {
    let n = n.clamp(1, 5) as f32;
    PAD + 24.0 + n * ROW + (n - 1.0) * 4.0 + 8.0 + 1.0 + 52.0 + PAD
}

impl App {
    fn cur_h(&self) -> f32 {
        self.open.value * self.height.value
    }
    fn panel_top(&self) -> f32 {
        WIN_H - T - self.cur_h()
    }
    /// Haut du contenu (le contenu est ancré au bas du panneau et découvert par sa montée).
    fn content_top(&self) -> f32 {
        self.panel_top() + self.cur_h() - self.height.value
    }
    fn list_rect(&self) -> D2D_RECT_F {
        let top = self.content_top() + PAD + 24.0;
        let n = self.filtered.len().clamp(1, 5) as f32;
        D2D_RECT_F { left: F + PAD, top, right: F + PW - PAD, bottom: top + n * ROW + (n - 1.0) * 4.0 }
    }
    fn row_rect(&self, i: usize) -> D2D_RECT_F {
        let l = self.list_rect();
        let top = l.top + i as f32 * (ROW + 4.0) - self.scroll;
        D2D_RECT_F { left: l.left, top, right: l.right, bottom: top + ROW }
    }
    fn search_rect(&self) -> D2D_RECT_F {
        let l = self.list_rect();
        D2D_RECT_F { left: l.left, top: l.bottom + 9.0, right: l.right, bottom: l.bottom + 9.0 + 52.0 }
    }
    fn sat_center_y(&self) -> f32 {
        self.sat_origin.1.clamp(SAT_H / 2.0 + 4.0, WIN_H - T - SAT_H / 2.0 - 4.0)
    }
    fn sat_rect(&self) -> D2D_RECT_F {
        let x = 2.0 * F + PW + GAP;
        let cy = self.sat_center_y();
        D2D_RECT_F { left: x, top: cy - SAT_H / 2.0, right: x + SW, bottom: cy + SAT_H / 2.0 }
    }

    fn refilter(&mut self) {
        self.filtered = self.catalog.filter(&self.query);
        self.current = 0;
        self.scroll = 0.0;
        self.sat_index = None;
        self.sat.target = 0.0;
        self.height.target = panel_h(self.filtered.len());
        if self.visible {
            self.update_mask();
        }
        self.hover_rows = vec![Fade::default(); self.filtered.len()];
        self.select_rows = vec![Fade::default(); self.filtered.len()];
        self.dirty = true;
    }

    fn moving(&self) -> bool {
        self.open.moving()
            || self.height.moving()
            || self.sat.moving()
            || self.hover_rows.iter().chain(self.hover_actions.iter()).any(|f| f.v != f.target)
            // La cible de sélection découle de `current` : un changement au repos relance l'animation.
            || self.select_rows.iter().enumerate().any(|(i, f)| f.v != if i == self.current { 1.0 } else { 0.0 })
            || self.hover_commands.v != self.hover_commands.target
    }

    fn step(&mut self) {
        let now = Instant::now();
        let dt = self.last_step.map(|t| (now - t).as_secs_f32()).unwrap_or(1.0 / self.refresh_hz as f32);
        self.last_step = Some(now);
        self.open.step(dt);
        self.height.step(dt);
        self.sat.step(dt);
        let (mh, ms) = (self.motion_hover, self.motion_selection);
        for (i, f) in self.select_rows.iter_mut().enumerate() {
            f.target = if i == self.current { 1.0 } else { 0.0 };
            f.step(dt, ms);
        }
        for f in self.hover_rows.iter_mut().chain(self.hover_actions.iter_mut()) {
            f.step(dt, mh);
        }
        self.hover_commands.step(dt, mh);
        if !self.moving() {
            self.last_step = None;
            if self.visible {
                self.update_mask();
            }
            if !self.is_open && self.open.value == 0.0 && self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
                self.query.clear();
                self.caret = 0;
                self.refilter();
            }
        }
        self.dirty = true;
    }

    // --- Actions -----------------------------------------------------------------------------------------------
    fn place(&mut self) {
        let mut p = POINT::default();
        if !self.bench {
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
        }
        let m = monitors::at(&self.monitors, p.x, p.y);
        self.refresh_hz = m.refresh_hz;
        self.output = output_for(m.handle).ok();
        if (m.scale - self.scale).abs() > f32::EPSILON {
            self.scale = m.scale;
            self.resize_surface();
        }
        let (w, h) = ((WIN_W * m.scale).round() as i32, (WIN_H * m.scale).round() as i32);
        let x = m.rect.left + (m.rect.right - m.rect.left) / 2 - ((F + PW / 2.0) * m.scale).round() as i32;
        let y = m.rect.bottom - h;
        unsafe {
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
        }
    }
    fn resize_surface(&mut self) {
        let (w, h) = ((WIN_W * self.scale).round() as u32, (WIN_H * self.scale).round() as u32);
        if let Ok(s) = unsafe { self.gpu.dcomp.CreateSurface(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED) } {
            unsafe {
                let _ = self._visual.SetContent(&s);
            }
            self.surface = s;
            self.icons.clear(); // les bitmaps dépendent du contexte ; rechargées à la demande
        }
    }
    fn update_mask(&self) {
        let k = self.scale;
        let r = |x: f32, y: f32, w: f32, h: f32| RECT {
            left: (x * k).floor() as i32,
            top: (y * k).floor() as i32,
            right: ((x + w) * k).ceil() as i32,
            bottom: ((y + h) * k).ceil() as i32,
        };
        // Hauteur réelle : on grandit tout de suite, on ne rétrécit qu'à l'arrêt (la région découpe aussi le rendu).
        let h = self.height.target.max(self.height.value).min(MAX_PANEL);
        let mut rects = vec![r(0.0, WIN_H - T - h, 2.0 * F + PW, h + T)];
        if self.sat_index.is_some() {
            let s = self.sat_rect();
            rects.push(r(s.left, s.top, SW, SAT_H));
        }
        let _ = frame::set_region(self.hwnd, &rects);
    }
    fn open_launcher(&mut self) {
        if !self.visible {
            self.place();
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }
        self.is_open = true;
        self.open.target = 1.0;
        self.update_mask();
        if !self.bench {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
            }
        }
        self.dirty = true;
    }
    fn close_launcher(&mut self) {
        self.is_open = false;
        self.sat_index = None;
        self.sat.target = 0.0;
        self.open.target = 0.0;
        self.dirty = true;
    }
    fn open_sat(&mut self, i: usize, origin: (f32, f32)) {
        if i >= self.filtered.len() {
            return;
        }
        self.current = i;
        self.sat_entry = self.filtered[i];
        self.sat_origin = origin;
        self.sat_index = Some(i);
        self.sat.target = 1.0;
        self.update_mask();
        self.dirty = true;
    }
    fn open_sat_current(&mut self) {
        let r = self.row_rect(self.current);
        self.open_sat(self.current, (r.right - 24.0, (r.top + r.bottom) / 2.0));
    }
    fn close_sat(&mut self) {
        self.sat_index = None;
        self.sat.target = 0.0;
        self.dirty = true;
    }
    fn escape(&mut self) {
        if self.sat_index.is_some() { self.close_sat() } else { self.close_launcher() }
    }
    fn move_selection(&mut self, d: i32) {
        if self.filtered.is_empty() {
            return;
        }
        self.current = (self.current as i32 + d).clamp(0, self.filtered.len() as i32 - 1) as usize;
        // Garder l'entrée courante visible.
        let top = self.current as f32 * (ROW + 4.0);
        let view = self.list_rect().bottom - self.list_rect().top;
        if top < self.scroll {
            self.scroll = top;
        } else if top + ROW > self.scroll + view {
            self.scroll = top + ROW - view;
        }
        self.dirty = true;
    }
    fn insert(&mut self, s: &str) {
        if self.select_all {
            self.query.clear();
            self.caret = 0;
            self.select_all = false;
        }
        let at = self.query.char_indices().nth(self.caret).map(|(i, _)| i).unwrap_or(self.query.len());
        self.query.insert_str(at, s);
        self.caret += s.chars().count();
        self.refilter();
    }
    fn backspace(&mut self) {
        if self.select_all {
            self.query.clear();
            self.caret = 0;
            self.select_all = false;
        } else if self.caret > 0 {
            let at = self.query.char_indices().nth(self.caret - 1).map(|(i, _)| i).unwrap_or(0);
            self.query.remove(at);
            self.caret -= 1;
        }
        self.refilter();
    }
    fn act(&mut self, a: &str) {
        match a {
            "open" => self.open_launcher(),
            "close" => self.close_launcher(),
            "down" => self.move_selection(1),
            "sat" => self.open_sat_current(),
            "satclose" => self.close_sat(),
            "esc" => self.escape(),
            "clear" => {
                self.query.clear();
                self.caret = 0;
                self.refilter();
            }
            a if a.starts_with("type:") => self.insert(&a[5..]),
            _ => {}
        }
    }

    // --- Rendu -------------------------------------------------------------------------------------------------
    fn icon(&mut self, ctx: &ID2D1DeviceContext, name: &str) -> Option<ID2D1Bitmap1> {
        if let Some(b) = self.icons.get(name) {
            return Some(b.clone());
        }
        let path = self.icon_files.get(name)?.clone();
        let b = unsafe { load_bitmap(ctx, &path) }.ok()?;
        self.icons.insert(name.to_string(), b.clone());
        Some(b)
    }

    fn format(&self, size: f32, medium: bool) -> Result<(IDWriteTextFormat, IDWriteInlineObject)> {
        let key = ((size * 10.0) as u32, medium);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let format = self.dwrite.CreateTextFormat(
                w!("Inter"),
                &self.fonts,
                if medium { DWRITE_FONT_WEIGHT_MEDIUM } else { DWRITE_FONT_WEIGHT_REGULAR },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("fr-fr"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let sign = self.dwrite.CreateEllipsisTrimmingSign(&format)?;
            let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
            format.SetTrimming(&trimming, &sign)?;
            self.formats.borrow_mut().insert(key, (format.clone(), sign.clone()));
            Ok((format, sign))
        }
    }

    fn text(&self, ctx: &ID2D1DeviceContext, s: &str, size: f32, medium: bool, color: D2D1_COLOR_F, rect: D2D_RECT_F) -> Result<()> {
        unsafe {
            let wide: Vec<u16> = s.encode_utf16().collect();
            let (format, _) = self.format(size, medium)?;
            let brush = ctx.CreateSolidColorBrush(&color, None)?;
            ctx.DrawText(&wide, &format, &rect, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            Ok(())
        }
    }

    fn text_width(&self, s: &str, size: f32) -> f32 {
        unsafe {
            let wide: Vec<u16> = s.encode_utf16().collect();
            let Ok((format, _)) = self.format(size, false) else { return 0.0 };
            let Ok(layout) = self.dwrite.CreateTextLayout(&wide, &format, 10_000.0, 100.0) else { return 0.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.widthIncludingTrailingWhitespace
        }
    }

    fn render(&mut self) -> Result<()> {
        unsafe {
            let mut off = POINT::default();
            let ctx: ID2D1DeviceContext = self.surface.BeginDraw(None, &mut off)?;
            let k = self.scale;
            ctx.SetDpi(96.0 * k, 96.0 * k);
            ctx.SetTransform(&Matrix3x2::translation(off.x as f32 / k, off.y as f32 / k));
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let result = self.draw(&ctx);
            self.surface.EndDraw()?;
            result?;
            self.gpu.dcomp.Commit()?;
            self.recorder.frame();
            let key = format!("{}|{}|{:?}|{}|{}|{}", self.query, self.current, self.sat_index, self.is_open, self.scroll, self.moving());
            if key != self.uia_key && !self.moving() {
                self.publish_uia();
                self.uia_key = key;
            }
            self.dirty = false;
            Ok(())
        }
    }

    fn fill(&self) -> D2D1_COLOR_F {
        let mut c = self.colors.surface;
        if self.translucent {
            c.a = 0.84;
        }
        c
    }

    fn draw(&mut self, ctx: &ID2D1DeviceContext) -> Result<()> {
        unsafe {
            let cur = self.cur_h();
            if cur > 0.25 {
                // Bande du cadre + congés concaves + panneau : un seul tracé.
                let fe = F.min(cur);
                let re = R.min(cur - fe).max(0.0);
                let top = self.panel_top();
                let (h, right, w) = (WIN_H, F + PW, 2.0 * F + PW);
                let base = if self.translucent { h - T } else { h };
                let path = self.gpu.d2d_factory.CreatePathGeometry()?;
                let sink = path.Open()?;
                let p = |x: f32, y: f32| Vector2 { x, y };
                let arc = |x: f32, y: f32, r: f32, cw: bool| D2D1_ARC_SEGMENT {
                    point: p(x, y),
                    size: D2D_SIZE_F { width: r, height: r },
                    rotationAngle: 0.0,
                    sweepDirection: if cw { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                    arcSize: D2D1_ARC_SIZE_SMALL,
                };
                sink.BeginFigure(p(0.0, base), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(p(0.0, h - T));
                sink.AddLine(p(F - fe, h - T));
                sink.AddArc(&arc(F, h - T - fe, fe, false));
                sink.AddLine(p(F, top + re));
                sink.AddArc(&arc(F + re, top, re, true));
                sink.AddLine(p(right - re, top));
                sink.AddArc(&arc(right, top + re, re, true));
                sink.AddLine(p(right, h - T - fe));
                sink.AddArc(&arc(right + fe, h - T, fe, false));
                sink.AddLine(p(w, h - T));
                sink.AddLine(p(w, base));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close()?;
                let brush = ctx.CreateSolidColorBrush(&self.fill(), None)?;
                ctx.FillGeometry(&path, &brush, None);

                // Contenu, découpé au panneau, en fondu à l'ouverture.
                ctx.PushAxisAlignedClip(&D2D_RECT_F { left: F, top, right, bottom: h - T }, D2D1_ANTIALIAS_MODE_ALIASED);
                let opacity = (self.open.value * 1.5).min(1.0);
                let layer = opacity < 0.999;
                if layer {
                    ctx.PushLayer(&D2D1_LAYER_PARAMETERS1 { contentBounds: D2D_RECT_F { left: F, top, right, bottom: h }, opacity, ..layer_params() }, None);
                }
                self.draw_content(ctx)?;
                if layer {
                    ctx.PopLayer();
                }
                ctx.PopAxisAlignedClip();
            }
            if self.sat.value > 0.001 {
                self.draw_satellite(ctx)?;
            }
            Ok(())
        }
    }

    fn draw_content(&mut self, ctx: &ID2D1DeviceContext) -> Result<()> {
        unsafe {
            let c = &self.colors;
            let ct = self.content_top();
            let header = if self.query.is_empty() { "Favoris" } else { "Résultats" };
            self.text(ctx, header, 11.0, false, c.text2, D2D_RECT_F { left: F + PAD + 12.0, top: ct + PAD, right: F + PW, bottom: ct + PAD + 16.0 })?;
            let list = self.list_rect();
            ctx.PushAxisAlignedClip(&list, D2D1_ANTIALIAS_MODE_ALIASED);
            for i in 0..self.filtered.len() {
                let r = self.row_rect(i);
                if r.bottom < list.top || r.top > list.bottom {
                    continue;
                }
                let e = self.catalog.entries[self.filtered[i]].clone();
                let sel = self.select_rows[i].v.max(if self.sat_index == Some(i) { 1.0 } else { 0.0 });
                let hov = self.hover_rows[i].v;
                if sel > 0.0 || hov > 0.0 {
                    let mut col = mix(self.colors.hover, self.colors.selected, sel);
                    col.a = sel.max(hov);
                    let b = ctx.CreateSolidColorBrush(&col, None)?;
                    ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 6.0, radiusY: 6.0 }, &b);
                }
                if self.select_rows[i].v > 0.0 {
                    let mut col = self.colors.focus;
                    col.a = self.select_rows[i].v;
                    let b = ctx.CreateSolidColorBrush(&col, None)?;
                    let cy = (r.top + r.bottom) / 2.0;
                    ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: r.left, top: cy - 10.0, right: r.left + 2.0, bottom: cy + 10.0 }, radiusX: 1.0, radiusY: 1.0 }, &b);
                }
                if let Some(bmp) = self.icon(ctx, &e.icon) {
                    let cy = (r.top + r.bottom) / 2.0;
                    ctx.DrawBitmap(&bmp, Some(&D2D_RECT_F { left: r.left + 12.0, top: cy - 16.0, right: r.left + 44.0, bottom: cy + 16.0 }), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
                }
                let tx = r.left + 12.0 + 32.0 + 12.0;
                let c = &self.colors;
                self.text(ctx, &e.name, 14.0, true, c.text1, D2D_RECT_F { left: tx, top: r.top + 7.0, right: r.right - 48.0, bottom: r.top + 27.0 })?;
                self.text(ctx, &e.description, 12.0, false, c.text2, D2D_RECT_F { left: tx, top: r.top + 27.0, right: r.right - 48.0, bottom: r.top + 45.0 })?;
                let mut dot = self.colors.text2;
                dot.a = if hov > 0.5 || sel > 0.5 { 1.0 } else { 0.6 };
                let b = ctx.CreateSolidColorBrush(&dot, None)?;
                let (cx, cy) = (r.right - 24.0, (r.top + r.bottom) / 2.0);
                for d in [-6.0, 0.0, 6.0] {
                    ctx.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: cx + d, y: cy }, radiusX: 1.5, radiusY: 1.5 }, &b);
                }
            }
            ctx.PopAxisAlignedClip();
            let c = &self.colors;
            let b = ctx.CreateSolidColorBrush(&c.steel, None)?;
            ctx.FillRectangle(&D2D_RECT_F { left: list.left, top: list.bottom + 8.0, right: list.right, bottom: list.bottom + 9.0 }, &b);

            // Champ de recherche.
            let s = self.search_rect();
            let focused = GetForegroundWindow() == self.hwnd || self.bench;
            if focused {
                let mut fc = c.focus;
                fc.a = 0.35;
                let b = ctx.CreateSolidColorBrush(&fc, None)?;
                ctx.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: s.left + 0.5, top: s.top + 0.5, right: s.right - 0.5, bottom: s.bottom - 0.5 }, radiusX: 6.0, radiusY: 6.0 }, &b, 1.0, None);
            }
            let b = ctx.CreateSolidColorBrush(&c.text2, None)?;
            let props = D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, ..Default::default() };
            let stroke = self.gpu.d2d_factory.CreateStrokeStyle(&props, None)?;
            let (lx, ly) = (s.left + 14.0, (s.top + s.bottom) / 2.0 - 8.0);
            ctx.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { x: lx + 6.5, y: ly + 6.5 }, radiusX: 5.5, radiusY: 5.5 }, &b, 1.5, &stroke);
            ctx.DrawLine(Vector2 { x: lx + 10.6, y: ly + 10.6 }, Vector2 { x: lx + 15.0, y: ly + 15.0 }, &b, 1.5, &stroke);
            let tx = s.left + 14.0 + 16.0 + 16.0;
            let empty = self.query.is_empty();
            let cmd_w = self.text_width("› Commandes", 12.0);
            let text_right = if empty { s.right - 12.0 - cmd_w - 12.0 } else { s.right - 12.0 };
            let tr = D2D_RECT_F { left: tx, top: s.top, right: text_right, bottom: s.bottom };
            if empty {
                self.text(ctx, "Rechercher…", 14.0, false, c.text3, tr)?;
                let col = mix(c.text2, c.text1, self.hover_commands.v);
                self.text(ctx, "› Commandes", 12.0, false, col, D2D_RECT_F { left: s.right - 12.0 - cmd_w, top: s.top, right: s.right, bottom: s.bottom })?;
            } else {
                let w = self.text_width(&self.query, 14.0);
                if self.select_all {
                    let b = ctx.CreateSolidColorBrush(&c.selected, None)?;
                    let cy = (s.top + s.bottom) / 2.0;
                    ctx.FillRectangle(&D2D_RECT_F { left: tx, top: cy - 10.0, right: tx + w, bottom: cy + 10.0 }, &b);
                }
                self.text(ctx, &self.query, 14.0, false, c.text1, tr)?;
            }
            if focused && self.caret_on && !self.select_all {
                let before: String = self.query.chars().take(self.caret).collect();
                let x = tx + self.text_width(&before, 14.0);
                let cy = (s.top + s.bottom) / 2.0;
                let b = ctx.CreateSolidColorBrush(&c.text1, None)?;
                ctx.FillRectangle(&D2D_RECT_F { left: x, top: cy - 9.0, right: x + 1.0, bottom: cy + 9.0 }, &b);
            }
            Ok(())
        }
    }

    fn draw_satellite(&mut self, ctx: &ID2D1DeviceContext) -> Result<()> {
        unsafe {
            let p = self.sat.value;
            let travel = (p / 0.35).min(1.0);
            let grow = ((p - 0.3) / 0.7).clamp(0.0, 1.0);
            let anchor = 2.0 * F + PW + GAP;
            let cy = self.sat_center_y();
            let (ox, oy) = self.sat_origin;
            let mut dot = self.colors.text2;
            dot.a = (1.0 - grow * 2.0).max(0.0);
            if dot.a > 0.0 {
                let b = ctx.CreateSolidColorBrush(&dot, None)?;
                let (x, y) = (ox + (anchor + 8.0 - ox) * travel, oy + (cy - oy) * travel);
                for d in [-6.0, 0.0, 6.0] {
                    ctx.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: x + d, y }, radiusX: 1.5, radiusY: 1.5 }, &b);
                }
            }
            if grow <= 0.0 {
                return Ok(());
            }
            let g2 = grow * grow * (3.0 - 2.0 * grow);
            let (w, h) = (14.0 + (SW - 14.0) * grow, 6.0 + (SAT_H - 6.0) * g2);
            let rect = D2D_RECT_F { left: anchor, top: cy - h / 2.0, right: anchor + w, bottom: cy + h / 2.0 };
            let radius = 3.0 + (R - 3.0) * grow;
            let mut fill = self.fill();
            fill.a *= (grow * 4.0).min(1.0);
            let b = ctx.CreateSolidColorBrush(&fill, None)?;
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &b);
            let content = ((grow - 0.6) / 0.4).max(0.0);
            if content <= 0.0 {
                return Ok(());
            }
            ctx.PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_ALIASED);
            ctx.PushLayer(&D2D1_LAYER_PARAMETERS1 { contentBounds: rect, opacity: content, ..layer_params() }, None);
            let top = cy - SAT_H / 2.0;
            let e = self.catalog.entries[self.sat_entry].clone();
            if let Some(bmp) = self.icon(ctx, &e.icon) {
                ctx.DrawBitmap(&bmp, Some(&D2D_RECT_F { left: anchor + 16.0, top: top + 16.0, right: anchor + 44.0, bottom: top + 44.0 }), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
            }
            let c = &self.colors;
            self.text(ctx, &e.name, 14.0, true, c.text1, D2D_RECT_F { left: anchor + 56.0, top: top + 12.0, right: anchor + SW - 16.0, bottom: top + 30.0 })?;
            self.text(ctx, "Actions disponibles", 12.0, false, c.text2, D2D_RECT_F { left: anchor + 56.0, top: top + 30.0, right: anchor + SW - 16.0, bottom: top + 46.0 })?;
            let b = ctx.CreateSolidColorBrush(&c.steel, None)?;
            ctx.FillRectangle(&D2D_RECT_F { left: anchor + 16.0, top: top + 54.0, right: anchor + SW - 16.0, bottom: top + 55.0 }, &b);
            for (i, a) in ACTIONS.iter().enumerate() {
                let r = D2D_RECT_F { left: anchor + 8.0, top: top + 63.0 + i as f32 * 36.0, right: anchor + SW - 8.0, bottom: top + 99.0 + i as f32 * 36.0 };
                if self.hover_actions[i].v > 0.0 {
                    let mut col = c.hover;
                    col.a = self.hover_actions[i].v;
                    let b = ctx.CreateSolidColorBrush(&col, None)?;
                    ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 6.0, radiusY: 6.0 }, &b);
                }
                self.text(ctx, a, 14.0, false, c.text1, D2D_RECT_F { left: r.left + 12.0, ..r })?;
            }
            ctx.PopLayer();
            ctx.PopAxisAlignedClip();
            Ok(())
        }
    }

    // --- Entrées souris ----------------------------------------------------------------------------------------
    fn hit_row(&self, x: f32, y: f32) -> Option<usize> {
        let l = self.list_rect();
        if !self.is_open || x < l.left || x > l.right || y < l.top || y > l.bottom {
            return None;
        }
        (0..self.filtered.len()).find(|&i| {
            let r = self.row_rect(i);
            y >= r.top && y < r.bottom
        })
    }
    fn hit_action(&self, x: f32, y: f32) -> Option<usize> {
        if self.sat_index.is_none() || self.sat.value < 0.9 {
            return None;
        }
        let s = self.sat_rect();
        if x < s.left + 8.0 || x > s.right - 8.0 {
            return None;
        }
        let i = ((y - (s.top + 63.0)) / 36.0).floor();
        (0.0..4.0).contains(&i).then_some(i as usize)
    }
    fn on_mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = Some((x, y));
        let row = self.hit_row(x, y);
        for (i, f) in self.hover_rows.iter_mut().enumerate() {
            f.target = if Some(i) == row { 1.0 } else { 0.0 };
        }
        let act = self.hit_action(x, y);
        for (i, f) in self.hover_actions.iter_mut().enumerate() {
            f.target = if Some(i) == act { 1.0 } else { 0.0 };
        }
        let s = self.search_rect();
        let cmd = self.query.is_empty() && x > s.right - 12.0 - self.text_width("› Commandes", 12.0) && x < s.right && y > s.top && y < s.bottom;
        self.hover_commands.target = if cmd { 1.0 } else { 0.0 };
        self.dirty = true;
    }
    fn on_click(&mut self, x: f32, y: f32, double: bool) {
        if let Some(i) = self.hit_action(x, y) {
            let _ = i;
            self.close_launcher();
            return;
        }
        if let Some(i) = self.hit_row(x, y) {
            let r = self.row_rect(i);
            if x > r.right - 40.0 {
                self.open_sat(i, (r.right - 24.0, (r.top + r.bottom) / 2.0));
            } else if double {
                self.close_launcher();
            } else {
                self.current = i;
                self.dirty = true;
            }
            return;
        }
        if self.hover_commands.target > 0.0 {
            self.query = ">".into();
            self.caret = 1;
            self.refilter();
        }
    }

    fn publish_uia(&self) {
        let mut wr = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut wr);
        }
        let k = self.scale;
        let to_screen = |r: D2D_RECT_F| RECT {
            left: wr.left + (r.left * k) as i32,
            top: wr.top + (r.top * k) as i32,
            right: wr.left + (r.right * k) as i32,
            bottom: wr.top + (r.bottom * k) as i32,
        };
        let model = uia::Model {
            window: wr,
            search_text: self.query.clone(),
            search: uia::Node { name: "Rechercher".into(), control: windows::Win32::UI::Accessibility::UIA_EditControlTypeId.0, rect: to_screen(self.search_rect()), focused: self.is_open, selected: false },
            list: uia::Node { name: (if self.query.is_empty() { "Favoris" } else { "Résultats" }).into(), control: windows::Win32::UI::Accessibility::UIA_ListControlTypeId.0, rect: to_screen(self.list_rect()), ..Default::default() },
            items: self
                .filtered
                .iter()
                .enumerate()
                .take(50)
                .map(|(i, &e)| uia::Node {
                    name: self.catalog.entries[e].name.clone(),
                    control: windows::Win32::UI::Accessibility::UIA_ListItemControlTypeId.0,
                    rect: to_screen(self.row_rect(i)),
                    focused: false,
                    selected: i == self.current,
                })
                .collect(),
            satellite: self.sat_index.map(|_| uia::Node {
                name: format!("Actions pour {}", self.catalog.entries[self.sat_entry].name),
                control: windows::Win32::UI::Accessibility::UIA_MenuControlTypeId.0,
                rect: to_screen(self.sat_rect()),
                ..Default::default()
            }),
            actions: if self.sat_index.is_some() {
                ACTIONS
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        let s = self.sat_rect();
                        uia::Node {
                            name: a.to_string(),
                            control: windows::Win32::UI::Accessibility::UIA_MenuItemControlTypeId.0,
                            rect: to_screen(D2D_RECT_F { left: s.left + 8.0, top: s.top + 63.0 + i as f32 * 36.0, right: s.right - 8.0, bottom: s.top + 99.0 + i as f32 * 36.0 }),
                            ..Default::default()
                        }
                    })
                    .collect()
            } else {
                vec![]
            },
        };
        uia::MODEL.with(|m| *m.borrow_mut() = model);
    }
}

fn layer_params() -> D2D1_LAYER_PARAMETERS1 {
    D2D1_LAYER_PARAMETERS1 {
        contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
        geometricMask: std::mem::ManuallyDrop::new(None),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: Matrix3x2::identity(),
        opacity: 1.0,
        opacityBrush: std::mem::ManuallyDrop::new(None),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    }
}

fn mix(a: D2D1_COLOR_F, b: D2D1_COLOR_F, k: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: a.r + (b.r - a.r) * k, g: a.g + (b.g - a.g) * k, b: a.b + (b.b - a.b) * k, a: a.a + (b.a - a.a) * k }
}

unsafe fn load_bitmap(ctx: &ID2D1DeviceContext, path: &str) -> Result<ID2D1Bitmap1> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let wide = HSTRING::from(path);
        let decoder = wic.CreateDecoderFromFilename(&wide, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
        ctx.CreateBitmapFromWicBitmap(&conv, None)
    }
}

fn output_for(hmon: windows::Win32::Graphics::Gdi::HMONITOR) -> Result<IDXGIOutput> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        for a in 0.. {
            let adapter = match factory.EnumAdapters1(a) {
                Ok(x) => x,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(e),
            };
            for o in 0.. {
                let output = match adapter.EnumOutputs(o) {
                    Ok(x) => x,
                    Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(e) => return Err(e),
                };
                if output.GetDesc()?.Monitor == hmon {
                    return Ok(output);
                }
            }
        }
        Err(Error::new(E_FAIL, "sortie DXGI introuvable"))
    }
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

const TIMER_CARET: usize = 1;
const TIMER_SCRIPT: usize = 2;

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pos = || {
        let x = (lp.0 & 0xffff) as i16 as f32;
        let y = ((lp.0 >> 16) & 0xffff) as i16 as f32;
        with_app(|a| (x / a.scale, y / a.scale)).unwrap_or((x, y))
    };
    let handled = match msg {
        WM_GETOBJECT if lp.0 as i32 == UiaRootObjectId => {
            return unsafe { windows::Win32::UI::Accessibility::UiaReturnRawElementProvider(hwnd, wp, lp, &uia::root(hwnd)) };
        }
        WM_MOUSEMOVE => {
            let (x, y) = pos();
            unsafe {
                let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut tme);
            }
            with_app(|a| a.on_mouse_move(x, y))
        }
        WM_MOUSELEAVE => with_app(|a| a.on_mouse_move(-1e6, -1e6)),
        WM_LBUTTONDOWN => {
            let (x, y) = pos();
            with_app(|a| a.on_click(x, y, false))
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = pos();
            with_app(|a| a.on_click(x, y, true))
        }
        WM_MOUSEWHEEL => with_app(|a| {
            let d = ((wp.0 >> 16) & 0xffff) as i16 as f32 / 120.0;
            let max = (a.filtered.len() as f32 * (ROW + 4.0) - 4.0 - (a.list_rect().bottom - a.list_rect().top)).max(0.0);
            a.scroll = (a.scroll - d * (ROW + 4.0)).clamp(0.0, max);
            a.dirty = true;
        }),
        WM_KEYDOWN => with_app(|a| {
            let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
            let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
            match VIRTUAL_KEY(wp.0 as u16) {
                VK_UP => a.move_selection(-1),
                VK_DOWN => a.move_selection(1),
                VK_RETURN => a.close_launcher(),
                VK_ESCAPE => a.escape(),
                VK_APPS => a.open_sat_current(),
                VK_F10 if shift => a.open_sat_current(),
                VK_BACK => a.backspace(),
                VK_LEFT => {
                    a.select_all = false;
                    a.caret = a.caret.saturating_sub(1);
                }
                VK_RIGHT => {
                    a.select_all = false;
                    a.caret = (a.caret + 1).min(a.query.chars().count());
                }
                VK_HOME => a.caret = 0,
                VK_END => a.caret = a.query.chars().count(),
                VK_A if ctrl => a.select_all = !a.query.is_empty(),
                _ => {}
            }
            a.caret_on = true;
            a.dirty = true;
        }),
        WM_CHAR => with_app(|a| {
            let unit = wp.0 as u16;
            if (0xD800..0xDC00).contains(&unit) {
                a.high_surrogate = Some(unit);
                return;
            }
            let units: Vec<u16> = a.high_surrogate.take().into_iter().chain([unit]).collect();
            let text: String = char::decode_utf16(units).filter_map(|c| c.ok()).filter(|c| !c.is_control()).collect();
            if !text.is_empty() {
                a.insert(&text);
            }
        }),
        WM_ACTIVATE => with_app(|a| {
            if (wp.0 & 0xffff) as u32 == WA_INACTIVE && a.is_open && !a.bench {
                a.close_launcher();
            }
            a.dirty = true;
        }),
        WM_MOUSEACTIVATE => return LRESULT(MA_ACTIVATE as isize),
        WM_HOTKEY => with_app(|a| if a.is_open { a.close_launcher() } else { a.open_launcher() }),
        WM_TIMER if wp.0 == TIMER_CARET => with_app(|a| {
            if a.visible {
                a.caret_on = !a.caret_on;
                a.dirty = true;
            }
        }),
        WM_TIMER if wp.0 == TIMER_SCRIPT => with_app(|a| {
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_SCRIPT);
            }
            if a.script_at < a.script.len() {
                let action = a.script[a.script_at].1.clone();
                a.script_at += 1;
                if !a.recorder.action(&action).expect("mesure") {
                    a.act(&action);
                }
                schedule(a);
            }
        }),
        _ => None,
    };
    if handled.is_some() && msg != WM_ACTIVATE {
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn schedule(a: &mut App) {
    if a.script_at < a.script.len() {
        unsafe {
            SetTimer(Some(a.hwnd), TIMER_SCRIPT, a.script[a.script_at].0.max(1) as u32, None);
        }
    } else if let Some(out) = a.bench_out.take() {
        let report = a.recorder.report("native", "windows-rs 0.101", a.refresh_hz, a.translucent);
        std::fs::write(&out, report).expect("écriture du rapport");
        unsafe { PostQuitMessage(0) };
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let translucent = args.iter().any(|a| a == "--translucent");
    let bench_out = arg("--bench");
    let pose = arg("--pose");
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };

    let tokens: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{SHARED}/DESIGN_TOKENS.json")).map_err(|e| Error::new(E_FAIL, e.to_string()))?).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let col = |path: &[&str]| {
        let mut v = &tokens["color"];
        for p in path {
            v = &v[*p];
        }
        frame::color(v.as_str().unwrap_or("#ff00ff"), 1.0)
    };
    let mons = monitors::enumerate()?;
    let gpu = frame::Gpu::new()?;
    let _frames = frame::Frames::new(&gpu, &mons, tokens["frame"]["thickness"].as_f64().unwrap_or(6.0) as f32, tokens["radius"]["window"].as_f64().unwrap_or(16.0) as f32, col(&["surface", "obsidian"]))?;

    unsafe {
        let instance = GetModuleHandleW(None)?;
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: w!("AzuriaS1bNative"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let m0 = mons[0];
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("AzuriaS1bNative"),
            w!("Azuria S1-b launcher (natif)"),
            WS_POPUP,
            0,
            0,
            (WIN_W * m0.scale) as i32,
            (WIN_H * m0.scale) as i32,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let target = gpu.dcomp.CreateTargetForHwnd(hwnd, true)?;
        let visual: IDCompositionVisual2 = gpu.dcomp.CreateVisual()?;
        let surface = gpu.dcomp.CreateSurface((WIN_W * m0.scale).round() as u32, (WIN_H * m0.scale).round() as u32, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
        visual.SetContent(&surface)?;
        target.SetRoot(&visual)?;

        // Police embarquée (Inter), via un jeu de polices DirectWrite construit depuis les fichiers.
        let dwrite: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let builder = dwrite.CreateFontSetBuilder()?;
        for f in ["Inter-Regular.ttf", "Inter-Medium.ttf"] {
            let file = dwrite.CreateFontFileReference(&HSTRING::from(format!("{SHARED}/fonts/{f}")), None)?;
            builder.AddFontFile(&file)?;
        }
        let set = builder.CreateFontSet()?;
        let fonts = dwrite.CreateFontCollectionFromFontSet(&set)?;

        let catalog = Catalog::load(&format!("{SHARED}/catalog.json")).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
        let icon_files = catalog.icons.iter().map(|n| (n.clone(), format!("{SHARED}/icons/{n}.png"))).collect();
        let motion = &tokens["motionMs"];
        let mut app = App {
            hwnd,
            scale: m0.scale,
            output: output_for(m0.handle).ok(),
            refresh_hz: m0.refresh_hz,
            gpu,
            _target: target,
            _visual: visual,
            surface,
            dwrite,
            fonts,
            icons: HashMap::new(),
            formats: RefCell::new(HashMap::new()),
            uia_key: String::new(),
            high_surrogate: None,
            icon_files,
            colors: Colors {
                surface: col(&["surface", "obsidian"]),
                steel: col(&["surface", "steel"]),
                text1: col(&["text", "primary"]),
                text2: col(&["text", "secondary"]),
                text3: col(&["text", "tertiary"]),
                hover: col(&["state", "hover"]),
                selected: col(&["state", "selected"]),
                focus: col(&["state", "focus"]),
            },
            motion_hover: motion["hover"].as_f64().unwrap_or(90.0) as f32,
            motion_selection: motion["selection"].as_f64().unwrap_or(120.0) as f32,
            translucent,
            catalog,
            monitors: mons,
            query: String::new(),
            caret: 0,
            select_all: false,
            caret_on: true,
            filtered: vec![],
            current: 0,
            scroll: 0.0,
            is_open: false,
            visible: false,
            sat_index: None,
            sat_entry: 0,
            sat_origin: (0.0, 0.0),
            open: Spring::new(0.0, 0.0005),
            height: Spring::new(panel_h(4), 0.05),
            sat: Spring::new(0.0, 0.0005),
            hover_rows: vec![],
            select_rows: vec![],
            hover_actions: [Fade::default(); 4],
            hover_commands: Fade::default(),
            mouse: None,
            last_step: None,
            dirty: true,
            bench: bench_out.is_some() || pose.is_some(),
            recorder: bench::Recorder::new(),
            script: bench_out.as_ref().map(|_| bench::scenario()).or(pose.as_deref().map(bench::pose)).unwrap_or_default(),
            script_at: 0,
            bench_out,
        };
        app.refilter();
        app.height.value = app.height.target;
        schedule(&mut app);
        RegisterHotKey(Some(hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32)?;
        SetTimer(Some(hwnd), TIMER_CARET, GetCaretBlinkTime(), None);
        APP.with(|a| *a.borrow_mut() = Some(app));
        // Requêtes des technologies d'assistance : différées, pour ne jamais ré-entrer dans l'état de l'application.
        uia::HANDLER.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |r| {
                let _ = with_app(|a| {
                    match r {
                        uia::Request::Select(i) => {
                            a.current = i.min(a.filtered.len().saturating_sub(1));
                        }
                        uia::Request::SetValue(v) => {
                            a.query = v;
                            a.caret = a.query.chars().count();
                            a.refilter();
                        }
                        uia::Request::Invoke(action) => {
                            let _ = action; // toutes les actions du banc ferment le launcher
                            a.close_launcher()
                        }
                    }
                    a.dirty = true;
                    a.uia_key.clear();
                });
            }))
        });

        // Boucle : au repos, le fil dort dans GetMessage ; en mouvement, une image par balayage de l'écran du
        // launcher, en traitant les messages entre deux images (animations interruptibles).
        let mut msg = MSG::default();
        loop {
            let moving = with_app(|a| a.moving()).unwrap_or(false);
            if moving {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            } else {
                match GetMessageW(&mut msg, None, 0, 0).0 {
                    -1 => return Err(Error::from_thread()),
                    0 => return Ok(()),
                    _ => {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
            let output = with_app(|a| {
                if a.moving() {
                    a.step();
                }
                if a.dirty && a.visible {
                    a.render()?;
                }
                Ok::<_, Error>(if a.moving() { Some(a.output.clone()) } else { None })
            });
            match output {
                Some(Ok(Some(Some(out)))) => out.WaitForVBlank()?,
                Some(Ok(Some(None))) => windows::Win32::Graphics::Dwm::DwmFlush()?,
                Some(Err(e)) => return Err(e),
                _ => {}
            }
        }
    }
}
