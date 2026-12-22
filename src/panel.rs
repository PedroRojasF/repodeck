//! RepoDeck mission control panel (egui) with Catppuccin Mocha / Latte themes, custom vector
//! icons, live git operations, and inline `NEXT.md` & `repodeck.toml` editing.

use crate::config::{self, Config};
use crate::icons::{self, Icon};
use crate::model::{age_text, age_text_long, ActivityKind, Alert, Class, Project, Snapshot};
use crate::ops::{self, TaskItem};
use crate::scan;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Painter, Pos2, Rect, Role, Sense, Shadow, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2,
    ViewportBuilder, ViewportCommand, WidgetInfo, WindowLevel,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, RECT};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetSystemMetrics, IsIconic, SetForegroundWindow, ShowWindow, SystemParametersInfoW,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETCLIENTAREAANIMATION,
    SPI_GETWORKAREA, SW_RESTORE, SW_SHOW,
};

#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    bg: Color32,
    rail_bg: Color32,
    card_bg: Color32,
    input_bg: Color32,
    code_bg: Color32,
    code_hdr: Color32,
    code_fg: Color32,
    ink: Color32,
    ink2: Color32,
    ink3: Color32,
    accent: Color32,
    accent_hover: Color32,
    accent_fg: Color32,
    accent_bg: Color32,
    accent_ring: Color32,
    alert: Color32,
    alert_hover: Color32,
    alert_fg: Color32,
    alert_bg: Color32,
    alert_ring: Color32,
    ok: Color32,
    ok_bg: Color32,
    warn: Color32,
    warn_bg: Color32,
    bar_muted: Color32,
    hover_soft: Color32,
    active_soft: Color32,
    sel_bg: Color32,
    btn_sec_bg: Color32,
    btn_sec_hover: Color32,
    line: Color32,
    ring: Color32,
    ring_strong: Color32,
    track: Color32,
}

impl Palette {
    /// Official Catppuccin Mocha.
    const fn mocha() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(30, 30, 46),            // #1E1E2E Base
            rail_bg: Color32::from_rgb(24, 24, 37),       // #181825 Mantle
            card_bg: Color32::from_rgb(40, 41, 61),       // #28293D Elevated Surface0
            input_bg: Color32::from_rgb(24, 24, 37),      // #181825 Mantle
            code_bg: Color32::from_rgb(17, 17, 27),       // #11111B Crust
            code_hdr: Color32::from_rgb(24, 24, 37),      // #181825 Mantle
            code_fg: Color32::from_rgb(205, 214, 244),    // #CDD6F4 Text
            ink: Color32::from_rgb(205, 214, 244),        // #CDD6F4 Text
            ink2: Color32::from_rgb(186, 194, 222),       // #BAC2DE Subtext1
            ink3: Color32::from_rgb(147, 153, 178),       // #9399B2 Overlay2
            accent: Color32::from_rgb(203, 166, 247),     // #CBA6F7 Mauve
            accent_hover: Color32::from_rgb(180, 190, 254), // #B4BEFE Lavender
            accent_fg: Color32::from_rgb(17, 17, 27),     // #11111B Crust
            accent_bg: Color32::from_rgb(51, 43, 71),
            accent_ring: Color32::from_rgb(112, 92, 146),
            alert: Color32::from_rgb(243, 139, 168),      // #F38BA8 Red
            alert_hover: Color32::from_rgb(235, 160, 172), // #EBA0AC Maroon
            alert_fg: Color32::from_rgb(17, 17, 27),      // #11111B Crust
            alert_bg: Color32::from_rgb(47, 34, 46),
            alert_ring: Color32::from_rgb(104, 62, 78),
            ok: Color32::from_rgb(166, 227, 161),         // #A6E3A1 Green
            ok_bg: Color32::from_rgb(35, 50, 47),
            warn: Color32::from_rgb(250, 179, 135),       // #FAB387 Peach
            warn_bg: Color32::from_rgb(52, 42, 42),
            bar_muted: Color32::from_rgb(137, 180, 250),  // #89B4FA Blue
            hover_soft: Color32::from_rgb(49, 50, 68),    // #313244 Surface0
            active_soft: Color32::from_rgb(69, 71, 90),   // #45475A Surface1
            sel_bg: Color32::from_rgb(49, 50, 68),
            btn_sec_bg: Color32::from_rgb(49, 50, 68),
            btn_sec_hover: Color32::from_rgb(62, 64, 86),
            line: Color32::from_rgb(49, 50, 68),
            ring: Color32::from_rgb(69, 71, 90),
            ring_strong: Color32::from_rgb(88, 91, 112),
            track: Color32::from_rgb(69, 71, 90),
        }
    }

    /// Official Catppuccin Latte (with WCAG AA ≥ 4.5:1 foreground contrast on muted, green, and peach).
    const fn latte() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(239, 241, 245),         // #EFF1F5 Base
            rail_bg: Color32::from_rgb(230, 233, 239),    // #E6E9EF Mantle
            card_bg: Color32::from_rgb(255, 255, 255),
            input_bg: Color32::from_rgb(245, 247, 250),
            code_bg: Color32::from_rgb(30, 30, 46),
            code_hdr: Color32::from_rgb(24, 24, 37),
            code_fg: Color32::from_rgb(205, 214, 244),
            ink: Color32::from_rgb(76, 79, 105),          // #4C4F69 Text
            ink2: Color32::from_rgb(92, 95, 119),         // #5C5F77 Subtext1
            ink3: Color32::from_rgb(94, 98, 120),         // #5E6278 AA-safe muted (≥ 4.9:1 on Mantle/Base/White)
            accent: Color32::from_rgb(136, 57, 239),      // #8839EF Mauve
            accent_hover: Color32::from_rgb(114, 135, 253), // #7287FD Lavender
            accent_fg: Color32::from_rgb(255, 255, 255),
            accent_bg: Color32::from_rgb(238, 229, 252),
            accent_ring: Color32::from_rgb(196, 164, 245),
            alert: Color32::from_rgb(210, 15, 57),        // #D20F39 Red
            alert_hover: Color32::from_rgb(184, 14, 50),
            alert_fg: Color32::from_rgb(255, 255, 255),
            alert_bg: Color32::from_rgb(249, 232, 237),
            alert_ring: Color32::from_rgb(232, 174, 188),
            ok: Color32::from_rgb(39, 116, 25),           // #277419 AA-safe Green (5.09:1 on ok_bg)
            ok_bg: Color32::from_rgb(230, 243, 229),
            warn: Color32::from_rgb(181, 69, 0),          // #B54500 AA-safe Peach (4.78:1 on warn_bg)
            warn_bg: Color32::from_rgb(252, 236, 227),
            bar_muted: Color32::from_rgb(30, 102, 245),   // #1E66F5 Blue
            hover_soft: Color32::from_rgba_premultiplied(76, 79, 105, 16),
            active_soft: Color32::from_rgba_premultiplied(76, 79, 105, 28),
            sel_bg: Color32::from_rgb(255, 255, 255),
            btn_sec_bg: Color32::from_rgb(255, 255, 255),
            btn_sec_hover: Color32::from_rgb(236, 239, 244),
            line: Color32::from_rgba_premultiplied(76, 79, 105, 24),
            ring: Color32::from_rgba_premultiplied(76, 79, 105, 34),
            ring_strong: Color32::from_rgba_premultiplied(76, 79, 105, 64),
            track: Color32::from_rgb(204, 208, 218),
        }
    }

    fn card_shadow(self) -> Shadow {
        if self.dark {
            Shadow::NONE
        } else {
            Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(12) }
        }
    }

    fn subtle_shadow(self) -> Shadow {
        if self.dark {
            Shadow::NONE
        } else {
            Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(14) }
        }
    }
}

const TARGET_WIDTH: f32 = 1100.0;
const TARGET_HEIGHT: f32 = 748.0;
const LEFT_W: f32 = 382.0;
const EDGE: f32 = 20.0;
const RELOAD: Duration = Duration::from_secs(10);
const STATE_VERSION: u8 = 4;

fn ui_font() -> FontFamily {
    FontFamily::Proportional
}
fn ui_med() -> FontFamily {
    FontFamily::Name("med".into())
}
fn ui_semi() -> FontFamily {
    FontFamily::Name("semi".into())
}
fn display() -> FontFamily {
    FontFamily::Name("display".into())
}
fn mono() -> FontFamily {
    FontFamily::Monospace
}

#[derive(Clone, Copy)]
struct WorkArea {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

fn work_area(scale: f32) -> WorkArea {
    let mut r = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0) };
    WorkArea {
        left: r.left as f32 / scale,
        top: r.top as f32 / scale,
        width: (r.right - r.left) as f32 / scale,
        height: (r.bottom - r.top) as f32 / scale,
    }
}

fn default_dark() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
struct SavedState {
    x: f32,
    y: f32,
    #[serde(default)]
    pinned: bool,
    #[serde(default = "default_dark")]
    dark: bool,
    #[serde(default)]
    version: u8,
}

fn state_path() -> std::path::PathBuf {
    config::state_dir().join("panel_state.json")
}

fn load_state(scale: f32) -> Option<SavedState> {
    let mut s: SavedState = serde_json::from_str(&std::fs::read_to_string(state_path()).ok()?).ok()?;
    if s.version < 3 {
        return None;
    }
    if s.version < STATE_VERSION {
        s.dark = true;
        s.version = STATE_VERSION;
        if let Ok(json) = serde_json::to_string(&s) {
            let _ = std::fs::write(state_path(), json);
        }
    }
    let (vx, vy, vw, vh) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN) as f32,
            GetSystemMetrics(SM_YVIRTUALSCREEN) as f32,
            GetSystemMetrics(SM_CXVIRTUALSCREEN) as f32,
            GetSystemMetrics(SM_CYVIRTUALSCREEN) as f32,
        )
    };
    let (px, py) = ((s.x + 80.0) * scale, (s.y + 40.0) * scale);
    (px >= vx && px <= vx + vw && py >= vy && py <= vy + vh).then_some(s)
}

/// Restores (if minimized) and focuses an already-open RepoDeck window.
pub fn focus_existing() -> bool {
    let title: Vec<u16> = "RepoDeck\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
    }
    true
}

/// Returns true if an existing RepoDeck window is currently minimized.
pub fn is_existing_minimized() -> bool {
    let title: Vec<u16> = "RepoDeck\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    !hwnd.is_null() && unsafe { IsIconic(hwnd) != 0 }
}

fn apply_visuals(ctx: &egui::Context, pal: Palette) {
    let mut v = if pal.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(pal.ink);
    v.panel_fill = pal.bg;
    v.window_fill = pal.card_bg;
    v.window_stroke = Stroke::new(1.0, pal.ring);
    v.extreme_bg_color = pal.input_bg;
    v.widgets.inactive.bg_fill = pal.card_bg;
    v.widgets.inactive.weak_bg_fill = pal.card_bg;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.ink2);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, pal.ink);
    v.selection.bg_fill = pal.accent_bg;
    v.selection.stroke = Stroke::new(1.0, pal.accent);
    v.text_cursor.stroke = Stroke::new(1.5, pal.accent);
    ctx.set_visuals(v);
}

/// Checks the Windows OS "Animation effects" setting (`prefers-reduced-motion`).
fn os_animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut enabled as *mut i32 as *mut _, 0) };
    ok == 0 || enabled != 0
}

fn config_mtime() -> Option<SystemTime> {
    std::fs::metadata(config::config_path()).ok()?.modified().ok()
}

pub fn run() {
    let name: Vec<u16> = "Local\\RepoDeckPanel\0".encode_utf16().collect();
    let _guard = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if _guard.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        focus_existing();
        return;
    }
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let scale = (unsafe { GetDpiForSystem() } as f32 / 96.0).max(1.0);
    let wa = work_area(scale);
    let animations = os_animations_enabled();

    let (cfg, config_error) = match Config::load() {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(e)),
    };
    let cfg_mtime = config_mtime();
    let snapshot = load_snapshot(&cfg);
    let w = TARGET_WIDTH.min((wa.width - 2.0 * EDGE).max(780.0));
    let h = TARGET_HEIGHT.min((wa.height - 2.0 * EDGE).max(540.0));
    let saved = load_state(scale);
    let pinned = saved.map(|s| s.pinned).unwrap_or(false);
    let dark = saved.map(|s| s.dark).unwrap_or(true);
    let pos = saved
        .map(|s| egui::pos2(s.x, s.y))
        .unwrap_or_else(|| egui::pos2(wa.left + (wa.width - w) * 0.5, wa.top + (wa.height - h) * 0.5));
    if saved.is_none() {
        let init_state = SavedState { x: pos.x, y: pos.y, pinned, dark, version: STATE_VERSION };
        if let Ok(json) = serde_json::to_string(&init_state) {
            let _ = std::fs::write(state_path(), json);
        }
    }

    let mut viewport = ViewportBuilder::default()
        .with_title("RepoDeck")
        .with_icon(Arc::new(window_icon()))
        .with_inner_size([w, h])
        .with_position(pos)
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(true);
    if pinned {
        viewport = viewport.with_always_on_top();
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    if let Err(err) = eframe::run_native(
        "RepoDeck",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            let pal = if dark { Palette::mocha() } else { Palette::latte() };
            apply_visuals(&cc.egui_ctx, pal);
            cc.egui_ctx.all_styles_mut(|s| {
                s.spacing.scroll = egui::style::ScrollStyle::floating();
            });
            let mut app = Panel {
                cfg,
                config_error,
                cfg_mtime,
                snapshot,
                tab: Tab::Today,
                filter: Filter::All,
                search: String::new(),
                selected: None,
                asked_focus: false,
                focus_search: false,
                pinned,
                dark,
                animations,
                last_reload: Instant::now(),
                started: Instant::now(),
                scanning: Arc::new(AtomicBool::new(false)),
                saved: saved.unwrap_or(SavedState { x: pos.x, y: pos.y, pinned, dark, version: STATE_VERSION }),
                tasks_for: None,
                tasks: Vec::new(),
                new_task: String::new(),
                note_for: None,
                note_draft: String::new(),
                confirm_hide: None,
                cmd_busy: false,
                cmd_rx: None,
                cmd_output: None,
                pick_rx: None,
                toast: None,
            };
            app.ensure_selection();
            Ok(Box::new(app))
        }),
    ) {
        let _ = std::fs::write(config::state_dir().join("error.log"), format!("eframe error: {err}\n"));
    }
}

fn window_icon() -> egui::IconData {
    const N: usize = 64;
    let mut px = vec![0u8; N * N * 4];
    let over = |px: &mut [u8], x: usize, y: usize, c: [f32; 3], a: f32| {
        let i = (y * N + x) * 4;
        let da = px[i + 3] as f32 / 255.0;
        let oa = a + da * (1.0 - a);
        if oa > 0.0 {
            for k in 0..3 {
                let d = px[i + k] as f32;
                px[i + k] = ((c[k] * a + d * da * (1.0 - a)) / oa).round() as u8;
            }
            px[i + 3] = (oa * 255.0).round() as u8;
        }
    };
    let edge = N as f32 / 32.0;
    let scale = 32.0 / N as f32;
    let cover = |d: f32| (0.5 - d * edge).clamp(0.0, 1.0);
    let rrect = |x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32| {
        let qx = (x - cx).abs() - (hw - r);
        let qy = (y - cy).abs() - (hh - r);
        (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
    };
    let base = [30.0, 30.0, 46.0];
    let ink = [205.0, 214.0, 244.0];
    let accent = [203.0, 166.0, 247.0];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = ((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let d = rrect(fx, fy, 16.0, 16.0, 13.5, 13.5, 6.0);
            over(&mut px, x, y, ink, cover(d));
            over(&mut px, x, y, base, cover(d + 2.0));
            for (row, hw, cx) in [(11.0, 6.5, 15.5), (16.0, 6.5, 15.5), (21.0, 4.5, 13.5)] {
                let b = rrect(fx, fy, cx, row, hw, 1.0, 1.0);
                over(&mut px, x, y, ink, cover(b));
            }
            let (dx, dy) = (fx - 24.5, fy - 7.5);
            let r = (dx * dx + dy * dy).sqrt();
            over(&mut px, x, y, base, cover(r - 5.8));
            over(&mut px, x, y, accent, cover(r - 4.2));
        }
    }
    egui::IconData { rgba: px, width: N as u32, height: N as u32 }
}

fn load_snapshot(cfg: &Config) -> Snapshot {
    std::fs::read_to_string(config::snapshot_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| scan::scan(cfg))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add("geist_reg", include_bytes!("../assets/fonts/Geist-Regular.ttf"));
    add("geist_med", include_bytes!("../assets/fonts/Geist-Medium.ttf"));
    add("geist_semi", include_bytes!("../assets/fonts/Geist-SemiBold.ttf"));
    add("geist_bold", include_bytes!("../assets/fonts/Geist-Bold.ttf"));
    add("geist_mono", include_bytes!("../assets/fonts/GeistMono-Regular.ttf"));

    fonts.families.insert(ui_font(), vec!["geist_reg".into()]);
    fonts.families.insert(ui_med(), vec!["geist_med".into()]);
    fonts.families.insert(ui_semi(), vec!["geist_semi".into()]);
    fonts.families.insert(display(), vec!["geist_bold".into()]);
    fonts.families.insert(mono(), vec!["geist_mono".into(), "geist_reg".into()]);
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Today,
    All,
    Risks,
    Activity,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Alerts,
    Active,
    Stalled,
    Unlisted,
    NoGit,
}

struct CmdOutput {
    project: String,
    title: String,
    body: String,
    ok: bool,
}

struct CmdMessage {
    output: CmdOutput,
    rescan: bool,
}

struct Toast {
    text: String,
    ok: bool,
    until: Instant,
}

struct Panel {
    cfg: Config,
    config_error: Option<String>,
    cfg_mtime: Option<SystemTime>,
    snapshot: Snapshot,
    tab: Tab,
    filter: Filter,
    search: String,
    selected: Option<String>,
    asked_focus: bool,
    focus_search: bool,
    pinned: bool,
    dark: bool,
    animations: bool,
    last_reload: Instant,
    started: Instant,
    scanning: Arc<AtomicBool>,
    saved: SavedState,
    tasks_for: Option<String>,
    tasks: Vec<TaskItem>,
    new_task: String,
    note_for: Option<String>,
    note_draft: String,
    confirm_hide: Option<String>,
    cmd_busy: bool,
    cmd_rx: Option<Receiver<CmdMessage>>,
    cmd_output: Option<CmdOutput>,
    pick_rx: Option<Receiver<Result<Option<String>, String>>>,
    toast: Option<Toast>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let _ = std::fs::write(config::panel_closed_path(), ms.to_string());
    }
}

impl Panel {
    fn pal(&self) -> Palette {
        if self.dark { Palette::mocha() } else { Palette::latte() }
    }

    fn set_toast(&mut self, text: impl Into<String>, ok: bool) {
        self.toast = Some(Toast { text: text.into(), ok, until: Instant::now() + Duration::from_secs(4) });
    }

    fn reload_config(&mut self) {
        self.cfg_mtime = config_mtime();
        match Config::load() {
            Ok(c) => {
                self.cfg = c;
                self.config_error = None;
            }
            Err(e) => {
                self.config_error = Some(e);
            }
        }
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.cmd_rx
            && let Ok(msg) = rx.try_recv()
        {
            self.cmd_busy = false;
            self.cmd_rx = None;
            let ok = msg.output.ok;
            let label = format!("{}: {}", msg.output.project, msg.output.title);
            self.cmd_output = Some(msg.output);
            self.set_toast(if ok { format!("{label} — done") } else { format!("{label} — failed") }, ok);
            if msg.rescan {
                self.rescan();
            }
        }
        if let Some(rx) = &self.pick_rx
            && let Ok(res) = rx.try_recv()
        {
            self.pick_rx = None;
            match res {
                Ok(Some(dir)) => match config::set_root(&dir) {
                    Ok(()) => {
                        self.reload_config();
                        self.set_toast(format!("Watching {dir}"), true);
                        self.rescan();
                    }
                    Err(e) => self.set_toast(e, false),
                },
                Ok(None) => {}
                Err(e) => self.set_toast(e, false),
            }
        }
        let minimized = ctx.input(|i| i.viewport().minimized) == Some(true);
        let is_scanning = self.scanning.load(Ordering::Relaxed);
        let picking = self.pick_rx.is_some();
        let every = if minimized {
            RELOAD
        } else if is_scanning && self.animations {
            Duration::from_millis(33)
        } else if is_scanning || self.cmd_busy || picking {
            Duration::from_millis(250)
        } else {
            RELOAD
        };
        let poll_interval = if is_scanning || self.cmd_busy { Duration::from_millis(450) } else { RELOAD };
        if self.last_reload.elapsed() >= poll_interval {
            self.last_reload = Instant::now();
            if let Some(s) = std::fs::read_to_string(config::snapshot_path())
                .ok()
                .and_then(|s| serde_json::from_str::<Snapshot>(&s).ok())
                && (s.generated_at != self.snapshot.generated_at
                    || s.projects.len() != self.snapshot.projects.len()
                    || (self.snapshot.projects.iter().all(|p| p.activity_kind == ActivityKind::Unknown)
                        && s.projects.iter().any(|p| p.activity_kind != ActivityKind::Unknown)))
            {
                self.snapshot = s;
                self.ensure_selection();
            }
            if config_mtime() != self.cfg_mtime {
                self.reload_config();
            }
        }
        if let Some(t) = &self.toast
            && Instant::now() >= t.until
        {
            self.toast = None;
        }
        ctx.request_repaint_after(every);
    }

    fn rescan(&mut self) {
        if self.scanning.swap(true, Ordering::Relaxed) {
            return;
        }
        let flag = Arc::clone(&self.scanning);
        std::thread::spawn(move || {
            let snap = scan::scan(&Config::load().unwrap_or_default());
            if let Ok(json) = serde_json::to_string(&snap) {
                let _ = std::fs::write(config::snapshot_path(), json);
            }
            flag.store(false, Ordering::Relaxed);
        });
    }

    fn pick_root_folder(&mut self) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pick_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(ops::pick_folder());
        });
    }

    fn run_git_async(&mut self, project: &Project, title: &str, args: Vec<String>, rescan: bool) {
        if self.cmd_busy {
            self.set_toast("Wait for the current command to finish", false);
            return;
        }
        let path = project.path.clone();
        let pname = project.name.clone();
        let title_owned = title.to_string();
        let (tx, rx) = mpsc::channel();
        self.cmd_busy = true;
        self.cmd_rx = Some(rx);
        self.set_toast(format!("Running {title_owned} in {pname}…"), true);
        std::thread::spawn(move || {
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let res = ops::run_git(&path, &arg_refs);
            let output = match res {
                Ok(body) => CmdOutput { project: pname, title: title_owned, body, ok: true },
                Err(body) => CmdOutput { project: pname, title: title_owned, body, ok: false },
            };
            let _ = tx.send(CmdMessage { output, rescan });
        });
    }

    fn remember_position(&mut self, ctx: &egui::Context) {
        let (rect, down, minimized) =
            ctx.input(|i| (i.viewport().outer_rect, i.pointer.any_down(), i.viewport().minimized));
        if down || minimized == Some(true) {
            return;
        }
        let Some(r) = rect else { return };
        if r.min.x < -10_000.0 || r.min.y < -10_000.0 {
            return;
        }
        let now = SavedState { x: r.min.x, y: r.min.y, pinned: self.pinned, dark: self.dark, version: STATE_VERSION };
        if (now.x - self.saved.x).abs() > 0.5
            || (now.y - self.saved.y).abs() > 0.5
            || now.pinned != self.saved.pinned
            || now.dark != self.saved.dark
            || self.saved.version < STATE_VERSION
        {
            self.saved = now;
            if let Ok(json) = serde_json::to_string(&now) {
                let _ = std::fs::write(state_path(), json);
            }
        }
    }

    fn urgency(p: &Project) -> u32 {
        let mut score = 0u32;
        for a in &p.alerts {
            score += match a {
                Alert::Unpushed(n) => 40 + (*n).min(30),
                Alert::Dirty(n) => 25 + (*n).min(20),
                Alert::NoRemote => 20,
                Alert::NoGit => 12,
            };
        }
        if p.class == Class::Active {
            score += 10;
        }
        score
    }

    fn matches_query_and_filter(&self, p: &Project, q: &str) -> bool {
        let ok_filter = match self.filter {
            Filter::All => true,
            Filter::Alerts => !p.alerts.is_empty(),
            Filter::Active => p.class == Class::Active,
            Filter::Stalled => p.class == Class::Stalled,
            Filter::Unlisted => !p.listed,
            Filter::NoGit => !p.is_git,
        };
        if !ok_filter {
            return false;
        }
        if q.is_empty() {
            return true;
        }
        p.name.to_lowercase().contains(q)
            || p.branch.as_deref().is_some_and(|b| b.to_lowercase().contains(q))
            || p.subject.as_deref().is_some_and(|s| s.to_lowercase().contains(q))
            || p.next.as_deref().is_some_and(|n| n.to_lowercase().contains(q))
    }

    fn visible_names(&self) -> Vec<String> {
        let q = self.search.trim().to_lowercase();
        let mut list: Vec<&Project> =
            self.snapshot.projects.iter().filter(|p| self.matches_query_and_filter(p, &q)).collect();
        match self.tab {
            Tab::Today => {
                if self.filter == Filter::All && q.is_empty() {
                    list.retain(|p| p.class != Class::Dormant || !p.alerts.is_empty());
                }
                list.sort_by(|a, b| Self::urgency(b).cmp(&Self::urgency(a)).then(b.last_activity.cmp(&a.last_activity)));
            }
            Tab::All => {
                list.sort_by(|a, b| b.last_activity.cmp(&a.last_activity).then(a.name.cmp(&b.name)));
            }
            Tab::Risks => {
                list.retain(|p| !p.alerts.is_empty() || p.ahead > 0);
                list.sort_by(|a, b| Self::urgency(b).cmp(&Self::urgency(a)).then(b.last_activity.cmp(&a.last_activity)));
            }
            Tab::Activity => {}
        }
        list.into_iter().map(|p| p.name.clone()).collect()
    }

    fn ensure_selection(&mut self) {
        let exists = self.selected.as_deref().is_some_and(|s| self.snapshot.projects.iter().any(|p| p.name == s));
        if !exists {
            let mut candidates: Vec<&Project> = self.snapshot.projects.iter().collect();
            candidates.sort_by(|a, b| Self::urgency(b).cmp(&Self::urgency(a)).then(b.last_activity.cmp(&a.last_activity)));
            self.selected = candidates.first().map(|p| p.name.clone());
        }
        self.sync_inspector_state();
    }

    fn select(&mut self, name: String) {
        if self.selected.as_deref() != Some(name.as_str()) {
            self.selected = Some(name);
            self.confirm_hide = None;
            self.sync_inspector_state();
        }
    }

    fn sync_inspector_state(&mut self) {
        let Some(name) = self.selected.clone() else { return };
        let Some(p) = self.snapshot.projects.iter().find(|p| p.name == name) else { return };
        if self.tasks_for.as_deref() != Some(name.as_str()) {
            self.tasks_for = Some(name.clone());
            self.tasks = ops::load_tasks(&p.path);
            self.new_task.clear();
        }
        if self.note_for.as_deref() != Some(name.as_str()) {
            self.note_for = Some(name);
            self.note_draft = p.next.clone().unwrap_or_default();
        }
    }

    fn risk_count(&self) -> usize {
        self.snapshot.projects.iter().filter(|p| !p.alerts.is_empty() || p.ahead > 0).count()
    }
}

impl eframe::App for Panel {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        if !self.asked_focus {
            self.asked_focus = true;
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            let stale = scan::now_unix() - self.snapshot.generated_at > 120;
            let legacy = !self.snapshot.projects.is_empty()
                && self.snapshot.projects.iter().all(|p| p.activity_kind == ActivityKind::Unknown);
            if stale || legacy {
                self.rescan();
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
            self.focus_search = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.egui_wants_keyboard_input() {
            if self.confirm_hide.is_some() {
                self.confirm_hide = None;
            } else if !self.search.is_empty() {
                self.search.clear();
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if !ctx.egui_wants_keyboard_input() && self.tab != Tab::Activity {
            let down = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown));
            let up = ctx.input(|i| i.key_pressed(egui::Key::ArrowUp));
            if down || up {
                let names = self.visible_names();
                if !names.is_empty() {
                    let cur = self.selected.as_deref().and_then(|s| names.iter().position(|n| n == s));
                    let next = match (cur, down) {
                        (Some(i), true) => (i + 1).min(names.len() - 1),
                        (Some(i), false) => i.saturating_sub(1),
                        (None, _) => 0,
                    };
                    self.select(names[next].clone());
                }
            }
        }

        self.refresh(&ctx);
        self.remember_position(&ctx);

        let pal = self.pal();

        egui::Panel::top("top-bar")
            .exact_size(50.0)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(pal.bg))
            .show(root, |ui| {
                self.top_bar(ui, pal);
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [Pos2::new(r.left(), r.bottom() - 0.5), Pos2::new(r.right(), r.bottom() - 0.5)],
                    Stroke::new(1.0, pal.line),
                );
            });

        let pal = self.pal();

        egui::Panel::bottom("status-bar")
            .exact_size(34.0)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(pal.bg))
            .show(root, |ui| {
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [Pos2::new(r.left(), r.top() + 0.5), Pos2::new(r.right(), r.top() + 0.5)],
                    Stroke::new(1.0, pal.line),
                );
                self.status_bar(ui, pal);
            });

        egui::Panel::left("left-rail")
            .exact_size(LEFT_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(pal.rail_bg).inner_margin(Margin::symmetric(14, 14)))
            .show(root, |ui| {
                self.left_column(ui, pal);
                let r = ui.max_rect().expand2(Vec2::new(14.0, 14.0));
                ui.painter().line_segment(
                    [Pos2::new(r.right() - 0.5, r.top()), Pos2::new(r.right() - 0.5, r.bottom())],
                    Stroke::new(1.0, pal.line),
                );
            });

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(pal.bg).inner_margin(Margin::symmetric(26, 18)))
            .show(root, |ui| {
                self.right_inspector(ui, pal);
            });

        let win_rect = root.max_rect();
        root.painter().rect_stroke(win_rect, CornerRadius::ZERO, Stroke::new(1.0, pal.ring), StrokeKind::Inside);
    }
}

impl Panel {
    fn top_bar(&mut self, ui: &mut Ui, pal: Palette) {
        let ctx = ui.ctx().clone();
        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), Sense::hover());
        let p = ui.painter();

        let mut lx = bar_rect.left() + 16.0;
        let logo_rect = Rect::from_center_size(Pos2::new(lx + 11.0, bar_rect.center().y), Vec2::splat(22.0));
        icons::draw_logo(p, logo_rect, pal.dark);
        lx = logo_rect.right() + 9.0;

        let brand_g = p.layout_no_wrap("RepoDeck".to_string(), FontId::new(16.5, display()), pal.ink);
        p.galley(Pos2::new(lx, bar_rect.center().y - brand_g.size().y * 0.5), brand_g.clone(), pal.ink);
        let brand_end = lx + brand_g.size().x;
        lx = brand_end + 22.0;

        let risk_n = self.risk_count();
        let total_n = self.snapshot.projects.len();
        let tabs = [
            (Tab::Today, "Today", None),
            (Tab::All, "All", Some((total_n, false))),
            (Tab::Risks, "Risks", Some((risk_n, risk_n > 0))),
            (Tab::Activity, "Activity", None),
        ];

        let mut tab_specs = Vec::with_capacity(4);
        let mut total_tabs_w = 6.0f32;
        for (tab, label, badge) in tabs {
            let lg = ui.painter().layout_no_wrap(label.to_string(), FontId::new(13.0, ui_semi()), pal.ink);
            let bg = badge.map(|(n, _)| ui.painter().layout_no_wrap(n.to_string(), FontId::new(11.0, mono()), pal.ink3));
            let w = lg.size().x + 20.0 + bg.as_ref().map(|g| g.size().x + 12.0).unwrap_or(0.0);
            tab_specs.push((tab, label, lg, bg, badge.map(|(_, alert)| alert).unwrap_or(false), w));
            total_tabs_w += w + 2.0;
        }
        total_tabs_w += 4.0;

        let seg_rect = Rect::from_min_size(Pos2::new(lx, bar_rect.center().y - 16.0), Vec2::new(total_tabs_w, 32.0));
        ui.painter().rect_filled(seg_rect, CornerRadius::same(8), pal.rail_bg);
        ui.painter().rect_stroke(seg_rect, CornerRadius::same(8), Stroke::new(1.0, pal.line), StrokeKind::Inside);

        let mut tx = seg_rect.left() + 3.0;
        for (tab, label, lg, bg, is_alert, w) in tab_specs {
            let active = self.tab == tab;
            let tr = Rect::from_min_size(Pos2::new(tx, seg_rect.top() + 3.0), Vec2::new(w, 26.0));
            let resp = ui.interact(tr, ui.scope_id().with(("tab", tab as u8)), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, label));
            if active {
                if !pal.dark {
                    ui.painter().add(pal.subtle_shadow().as_shape(tr, CornerRadius::same(5)));
                }
                ui.painter().rect_filled(tr, CornerRadius::same(5), pal.card_bg);
                ui.painter().rect_stroke(tr, CornerRadius::same(5), Stroke::new(1.0, pal.ring), StrokeKind::Inside);
            } else if resp.hovered() {
                ui.painter().rect_filled(tr, CornerRadius::same(5), pal.hover_soft);
            }
            if resp.has_focus() {
                ui.painter().rect_stroke(tr, CornerRadius::same(5), Stroke::new(2.0, pal.ring_strong), StrokeKind::Outside);
            }
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            let tc = if active || resp.hovered() { pal.ink } else { pal.ink2 };
            let text_x = tr.left() + 10.0;
            ui.painter().galley(Pos2::new(text_x, tr.center().y - lg.size().y * 0.5), lg.clone(), tc);
            if let Some(badge_g) = bg {
                let bx = text_x + lg.size().x + 6.0;
                let pill_w = badge_g.size().x + 8.0;
                let pill_r = Rect::from_min_size(Pos2::new(bx, tr.center().y - 8.5), Vec2::new(pill_w, 17.0));
                let (pbg, pfg) = if is_alert { (pal.alert_bg, pal.alert) } else { (pal.hover_soft, pal.ink2) };
                ui.painter().rect_filled(pill_r, CornerRadius::same(8), pbg);
                ui.painter().galley(pill_r.center() - badge_g.size() * 0.5, badge_g, pfg);
            }
            if resp.clicked() {
                self.tab = tab;
                if tab != Tab::Today {
                    self.filter = Filter::All;
                }
            }
            tx = tr.right() + 2.0;
        }
        lx = seg_rect.right();

        let is_scanning = self.scanning.load(Ordering::Relaxed);
        let spin = if is_scanning && self.animations {
            (self.started.elapsed().as_secs_f32() * 5.0) % (2.0 * std::f32::consts::PI)
        } else {
            0.0
        };

        let mut rx = bar_rect.right() - 12.0;
        let close_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: rx - 30.0, cy: bar_rect.center().y, icon: Icon::Close, active: false, danger_hover: true, tip: "Close panel (tray stays active)" },
        );
        if close_r.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        rx = close_r.rect.left() - 4.0;

        let min_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: rx - 30.0, cy: bar_rect.center().y, icon: Icon::Minimize, active: false, danger_hover: false, tip: "Minimize to taskbar" },
        );
        if min_r.clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        rx = min_r.rect.left() - 10.0;

        ui.painter().line_segment(
            [Pos2::new(rx, bar_rect.center().y - 7.0), Pos2::new(rx, bar_rect.center().y + 7.0)],
            Stroke::new(1.0, pal.ring),
        );
        rx -= 10.0;

        let pin_tip = if self.pinned { "Always on top (click to unpin)" } else { "Pin always on top" };
        let pin_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: rx - 30.0, cy: bar_rect.center().y, icon: Icon::Pin(self.pinned), active: self.pinned, danger_hover: false, tip: pin_tip },
        );
        if pin_r.clicked() {
            self.pinned = !self.pinned;
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.pinned {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            }));
        }
        rx = pin_r.rect.left() - 4.0;

        let theme_icon = if self.dark { Icon::Sun } else { Icon::Moon };
        let theme_tip = if self.dark { "Switch to Catppuccin Latte (light)" } else { "Switch to Catppuccin Mocha (dark)" };
        let theme_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: rx - 30.0, cy: bar_rect.center().y, icon: theme_icon, active: false, danger_hover: false, tip: theme_tip },
        );
        if theme_r.clicked() {
            self.dark = !self.dark;
            let next_pal = self.pal();
            apply_visuals(&ctx, next_pal);
            self.set_toast(if self.dark { "Theme: Catppuccin Mocha" } else { "Theme: Catppuccin Latte" }, true);
        }
        rx = theme_r.rect.left() - 4.0;

        let ref_tip = if is_scanning { "Scanning repositories…" } else { "Rescan all repositories now" };
        let ref_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: rx - 30.0, cy: bar_rect.center().y, icon: Icon::Refresh(spin), active: is_scanning, danger_hover: false, tip: ref_tip },
        );
        if ref_r.clicked() {
            self.rescan();
        }
        rx = ref_r.rect.left();

        if rx > lx + 12.0 {
            let drag_r = Rect::from_min_max(Pos2::new(lx + 4.0, bar_rect.top()), Pos2::new(rx - 4.0, bar_rect.bottom()));
            let d = ui.interact(drag_r, ui.scope_id().with("drag-topbar"), Sense::drag());
            if d.hovered() {
                ctx.set_cursor_icon(CursorIcon::Grab);
            }
            if d.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
        let brand_drag = Rect::from_min_max(bar_rect.min, Pos2::new(brand_end + 8.0, bar_rect.bottom()));
        let db = ui.interact(brand_drag, ui.scope_id().with("drag-brand"), Sense::drag());
        if db.hovered() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        if db.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    fn left_column(&mut self, ui: &mut Ui, pal: Palette) {
        let search_id = ui.scope_id().with("search-input");
        let search_focused = ui.ctx().memory(|m| m.has_focus(search_id));
        let search_frame = Frame::NONE
            .fill(pal.card_bg)
            .stroke(Stroke::new(if search_focused { 1.5 } else { 1.0 }, if search_focused { pal.accent } else { pal.ring }))
            .corner_radius(CornerRadius::same(7))
            .shadow(pal.subtle_shadow())
            .inner_margin(Margin { left: 10, right: 8, top: 6, bottom: 6 });
        search_frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                icons::draw(ui.painter(), ir, Icon::Search, if search_focused { pal.accent } else { pal.ink3 });

                let clear_w = if self.search.is_empty() { 0.0 } else { 22.0 };
                let input_w = (ui.available_width() - clear_w).max(80.0);
                let resp = ui.add_sized(
                    Vec2::new(input_w, 18.0),
                    TextEdit::singleline(&mut self.search)
                        .id(search_id)
                        .frame(Frame::NONE)
                        .text_color(pal.ink)
                        .hint_text("Search repo, branch, or commit…")
                        .font(FontId::new(13.0, ui_font())),
                );
                resp.widget_info(|| WidgetInfo::labeled(Role::Search, true, "Search repositories"));
                if self.focus_search {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if !self.search.is_empty() {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    cresp.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear search"));
                    if cresp.hovered() {
                        ui.painter().circle_filled(cr.center(), 8.5, pal.hover_soft);
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    icons::draw(ui.painter(), Rect::from_center_size(cr.center(), Vec2::splat(11.0)), Icon::Close, pal.ink2);
                    if cresp.clicked() {
                        self.search.clear();
                    }
                }
            });
        });
        ui.add_space(10.0);

        if self.tab == Tab::Activity {
            self.activity_feed(ui, pal);
            return;
        }

        if self.tab == Tab::Today {
            let active_n = self.snapshot.of_class(Class::Active).count();
            let alerts_n = self.snapshot.alert_count();
            let weekly_now = self.snapshot.weekly_total().last().copied().unwrap_or(0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = (ui.available_width() - 16.0) / 3.0;
                if kpi_card(ui, pal, w, &active_n.to_string(), "active", pal.ok, self.filter == Filter::Active) {
                    self.filter = if self.filter == Filter::Active { Filter::All } else { Filter::Active };
                }
                let ac = if alerts_n > 0 { pal.alert } else { pal.ok };
                if kpi_card(ui, pal, w, &alerts_n.to_string(), "alerts", ac, self.filter == Filter::Alerts) {
                    self.filter = if self.filter == Filter::Alerts { Filter::All } else { Filter::Alerts };
                }
                if kpi_card(ui, pal, w, &weekly_now.to_string(), "commits 7d", pal.accent, false) {
                    self.tab = Tab::Activity;
                }
            });
            ui.add_space(10.0);
        }

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            for (f, label) in [
                (Filter::All, "All"),
                (Filter::Alerts, "Alerts"),
                (Filter::Active, "Active"),
                (Filter::Stalled, "Stalled"),
                (Filter::Unlisted, "Unlisted"),
                (Filter::NoGit, "No git"),
            ] {
                if small_chip(ui, pal, label, self.filter == f, f == Filter::Alerts).clicked() {
                    self.filter = f;
                }
            }
        });
        ui.add_space(10.0);

        let q = self.search.trim().to_lowercase();
        let mut projects: Vec<Project> =
            self.snapshot.projects.iter().filter(|p| self.matches_query_and_filter(p, &q)).cloned().collect();

        match self.tab {
            Tab::Today => {
                if self.filter == Filter::All && q.is_empty() {
                    projects.retain(|p| p.class != Class::Dormant || !p.alerts.is_empty());
                }
                projects.sort_by(|a, b| Self::urgency(b).cmp(&Self::urgency(a)).then(b.last_activity.cmp(&a.last_activity)));
            }
            Tab::All => {
                projects.sort_by(|a, b| b.last_activity.cmp(&a.last_activity).then(a.name.cmp(&b.name)));
            }
            Tab::Risks => {
                projects.retain(|p| !p.alerts.is_empty() || p.ahead > 0);
                projects.sort_by(|a, b| Self::urgency(b).cmp(&Self::urgency(a)).then(b.last_activity.cmp(&a.last_activity)));
            }
            Tab::Activity => {}
        }

        let heading = match self.tab {
            Tab::Today if self.filter == Filter::All && q.is_empty() => format!("Priority queue · {}", projects.len()),
            Tab::Risks => format!("At risk · {}", projects.len()),
            _ => format!("Repositories · {}", projects.len()),
        };
        ui.label(egui::RichText::new(heading).font(FontId::new(12.0, ui_med())).color(pal.ink3));
        ui.add_space(6.0);

        let mut clicked_name = None;
        let mut clear_filters = false;
        let mut trigger_rescan = false;
        let mut trigger_pick = false;
        let roots = self.cfg.all_roots();
        let roots_preview = if roots.is_empty() { "No folder configured yet".to_string() } else { roots.join(", ") };
        egui::ScrollArea::vertical().id_salt("left-list").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if self.snapshot.projects.is_empty() {
                ui.add_space(16.0);
                card(
                    ui,
                    pal,
                    if roots.is_empty() { "Choose your projects folder" } else { "No repositories found" },
                    |ui| {
                        ui.label(
                            egui::RichText::new(if roots.is_empty() {
                                "Pick the folder where you keep your repositories so RepoDeck can watch them.".to_string()
                            } else {
                                format!("Watching: {roots_preview}")
                            })
                            .font(FontId::new(12.5, ui_font()))
                            .color(pal.ink2),
                        );
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                            if icon_label_btn(ui, pal, Icon::Folder, "Choose folder…", BtnStyle::Primary, "Select your projects root folder") {
                                trigger_pick = true;
                            }
                            if !roots.is_empty()
                                && icon_label_btn(ui, pal, Icon::Refresh(0.0), "Rescan", BtnStyle::Secondary, "Rescan folders now")
                            {
                                trigger_rescan = true;
                            }
                        });
                    },
                );
            } else if projects.is_empty() {
                ui.add_space(16.0);
                card(ui, pal, "No matching repositories", |ui| {
                    ui.label(
                        egui::RichText::new("Nothing matches the current search or filter.")
                            .font(FontId::new(12.5, ui_font()))
                            .color(pal.ink3),
                    );
                    ui.add_space(8.0);
                    if icon_label_btn(ui, pal, Icon::Close, "Clear filters", BtnStyle::Secondary, "Reset search and active filter") {
                        clear_filters = true;
                    }
                });
            }
            for p in &projects {
                let is_sel = self.selected.as_deref() == Some(p.name.as_str());
                if left_row(ui, pal, p, is_sel) {
                    clicked_name = Some(p.name.clone());
                }
            }
        });
        if clear_filters {
            self.search.clear();
            self.filter = Filter::All;
        }
        if trigger_pick {
            self.pick_root_folder();
        }
        if trigger_rescan {
            self.rescan();
        }
        if let Some(n) = clicked_name {
            self.select(n);
        }
    }

    fn activity_feed(&mut self, ui: &mut Ui, pal: Palette) {
        let q = self.search.trim().to_lowercase();
        let now = scan::now_unix();
        let mut events: Vec<(i64, String, String)> = Vec::new();
        for p in &self.snapshot.projects {
            for c in &p.recent_commits {
                if q.is_empty() || p.name.to_lowercase().contains(&q) || c.subject.to_lowercase().contains(&q) {
                    events.push((c.timestamp, p.name.clone(), c.subject.clone()));
                }
            }
        }
        events.sort_by_key(|b| std::cmp::Reverse(b.0));
        ui.label(
            egui::RichText::new(format!("Recent commits · {}", events.len()))
                .font(FontId::new(12.0, ui_med()))
                .color(pal.ink3),
        );
        ui.add_space(6.0);
        let mut pick = None;
        egui::ScrollArea::vertical().id_salt("activity-feed").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if events.is_empty() {
                ui.label(egui::RichText::new("No recent commits.").font(FontId::new(13.0, ui_font())).color(pal.ink3));
            }
            for (ts, pname, subj) in events.iter().take(60) {
                let d = ((now - *ts).max(0)) / 86_400;
                let is_sel = self.selected.as_deref() == Some(pname.as_str());
                let frame = Frame::NONE
                    .fill(if is_sel { pal.sel_bg } else { Color32::TRANSPARENT })
                    .stroke(if is_sel { Stroke::new(1.0, pal.ring) } else { Stroke::NONE })
                    .inner_margin(Margin::symmetric(10, 7))
                    .corner_radius(CornerRadius::same(7));
                let r = frame
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(pname).font(FontId::new(12.5, ui_semi())).color(pal.ink));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(egui::RichText::new(age_text(d)).font(FontId::new(11.0, mono())).color(pal.ink3));
                            });
                        });
                        let msg = if subj.is_empty() { "(no message)" } else { subj.as_str() };
                        ui.label(egui::RichText::new(msg).font(FontId::new(12.0, ui_font())).color(pal.ink2));
                    })
                    .response;
                let click = ui.interact(r.rect, ui.scope_id().with(("ev", pname, *ts)), Sense::click());
                if click.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if click.clicked() {
                    pick = Some(pname.clone());
                }
            }
        });
        if let Some(n) = pick {
            self.select(n);
        }
    }

    fn right_inspector(&mut self, ui: &mut Ui, pal: Palette) {
        if let Some(err_msg) = self.config_error.clone() {
            let mut retry = false;
            Frame::NONE
                .fill(pal.alert_bg)
                .stroke(Stroke::new(1.0, pal.alert_ring))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            icons::draw(ui.painter(), ir, Icon::Alert, pal.alert);
                            ui.label(egui::RichText::new("Could not parse repodeck.toml").font(FontId::new(13.0, ui_semi())).color(pal.alert));
                        });
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(&err_msg).font(FontId::new(12.0, mono())).color(pal.ink));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if icon_label_btn(ui, pal, Icon::Sliders, "Open repodeck.toml", BtnStyle::Secondary, "Fix configuration file") {
                                let _ = ops::open_file(&config::config_path());
                            }
                            if icon_label_btn(ui, pal, Icon::Refresh(0.0), "Retry", BtnStyle::Secondary, "Reload repodeck.toml") {
                                retry = true;
                            }
                        });
                    });
                });
            ui.add_space(12.0);
            if retry {
                self.reload_config();
                self.rescan();
            }
        }

        let Some(sel_name) = self.selected.clone() else {
            let roots = self.cfg.all_roots();
            let mut do_rescan = false;
            let mut do_pick = false;
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(
                        egui::RichText::new(if roots.is_empty() {
                            "Welcome to RepoDeck"
                        } else if self.snapshot.projects.is_empty() {
                            "No repositories detected yet"
                        } else {
                            "Select a repository to inspect and take action"
                        })
                        .font(FontId::new(18.0, display()))
                        .color(pal.ink),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(if roots.is_empty() {
                            "Select the folder containing your local projects to get started.".to_string()
                        } else {
                            format!("Watching: {}", roots.join(", "))
                        })
                        .font(FontId::new(12.5, if roots.is_empty() { ui_font() } else { mono() }))
                        .color(pal.ink3),
                    );
                    if self.snapshot.projects.is_empty() {
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if icon_label_btn(ui, pal, Icon::Folder, "Choose folder…", BtnStyle::Primary, "Select your projects root folder") {
                                do_pick = true;
                            }
                            if icon_label_btn(ui, pal, Icon::Sliders, "Open repodeck.toml", BtnStyle::Secondary, "Edit configuration file") {
                                let _ = ops::open_file(&config::config_path());
                            }
                            if !roots.is_empty()
                                && icon_label_btn(ui, pal, Icon::Refresh(0.0), "Rescan", BtnStyle::Secondary, "Scan folders again")
                            {
                                do_rescan = true;
                            }
                        });
                    }
                });
            });
            if do_pick {
                self.pick_root_folder();
            }
            if do_rescan {
                self.rescan();
            }
            return;
        };
        let Some(p) = self.snapshot.projects.iter().find(|p| p.name == sel_name).cloned() else {
            return;
        };
        self.sync_inspector_state();
        let now = scan::now_unix();
        let editor_label = self.cfg.editor_label();
        let editor_cmd = self.cfg.editor.clone();
        let terminal_cmd = self.cfg.terminal.clone();

        egui::ScrollArea::vertical().id_salt("inspector").auto_shrink([false, false]).show(ui, |ui| {
            // ---- Hero ----
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (status_txt, fg, bg) = match p.class {
                    Class::Active => ("Active", pal.ok, pal.ok_bg),
                    Class::Stalled => ("Stalled", pal.warn, pal.warn_bg),
                    Class::Dormant => ("Dormant", pal.ink2, pal.hover_soft),
                };
                dot_badge(ui, status_txt, fg, bg);
                if p.quiet {
                    muted_tag(ui, pal, "Muted");
                }
                if !p.listed {
                    muted_tag(ui, pal, "Unlisted");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{} · {}", age_text_long(p.age_days), p.activity_kind.label()))
                            .font(FontId::new(12.0, ui_med()))
                            .color(pal.ink3),
                    );
                });
            });
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&p.name).font(FontId::new(26.0, display())).color(pal.ink));
            ui.add_space(2.0);
            ui.label(egui::RichText::new(&p.path).font(FontId::new(12.0, mono())).color(pal.ink3));
            ui.add_space(14.0);

            // ---- Quick launch bar ----
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                if icon_label_btn(
                    ui,
                    pal,
                    Icon::Code,
                    &editor_label,
                    BtnStyle::Primary,
                    &format!("Open folder in {editor_label}"),
                ) {
                    match ops::open_editor(&p.path, &editor_cmd) {
                        Ok(()) => self.set_toast(format!("Opening {} in {editor_label}…", p.name), true),
                        Err(e) => self.set_toast(e, false),
                    }
                }
                if icon_label_btn(ui, pal, Icon::Terminal, "Terminal", BtnStyle::Secondary, "Open terminal in this folder")
                    && let Err(e) = ops::open_terminal(&p.path, &terminal_cmd)
                {
                    self.set_toast(e, false);
                }
                if icon_label_btn(ui, pal, Icon::Folder, "Folder", BtnStyle::Secondary, "Open in File Explorer")
                    && let Err(e) = ops::open_folder(&p.path)
                {
                    self.set_toast(e, false);
                }
                if let Some(url) = p.remote_url.as_deref().and_then(ops::remote_web_url)
                    && icon_label_btn(ui, pal, Icon::External, "Remote", BtnStyle::Secondary, &format!("Open {url} in browser"))
                    && let Err(e) = ops::open_url(&url)
                {
                    self.set_toast(e, false);
                }
            });
            ui.add_space(16.0);

            // ---- Alerts ----
            if !p.alerts.is_empty() {
                Frame::NONE
                    .fill(pal.alert_bg)
                    .stroke(Stroke::new(1.0, pal.alert_ring))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                icons::draw(ui.painter(), ir, Icon::Alert, pal.alert);
                                ui.label(egui::RichText::new("Needs attention").font(FontId::new(13.0, ui_semi())).color(pal.alert));
                            });
                            ui.add_space(5.0);
                            for a in &p.alerts {
                                ui.label(
                                    egui::RichText::new(format!("{} — {}", a.text(), a.detail()))
                                        .font(FontId::new(13.0, ui_font()))
                                        .color(pal.ink),
                                );
                            }
                        });
                    });
                ui.add_space(14.0);
            }

            // ---- Git Control ----
            let git_enabled = !self.cmd_busy;
            card(ui, pal, if self.cmd_busy { "Git Control · Running…" } else { "Git Control" }, |ui| {
                if p.is_git {
                    let branch = p.branch.as_deref().unwrap_or("—");
                    let remote = p.remote_url.as_deref().unwrap_or("local only (no remote)");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        let (br, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        icons::draw(ui.painter(), br, Icon::GitBranch, pal.accent);
                        ui.label(egui::RichText::new(branch).font(FontId::new(12.0, mono())).color(pal.ink));
                        ui.label(egui::RichText::new("·").font(FontId::new(12.0, ui_font())).color(pal.ink3));
                        ui.label(egui::RichText::new(remote).font(FontId::new(11.5, mono())).color(pal.ink2));
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        if p.dirty_modified == 0 && p.dirty_untracked == 0 {
                            muted_tag(ui, pal, "Clean working tree");
                        } else {
                            if p.dirty_modified > 0 {
                                muted_tag(ui, pal, &format!("{} modified", p.dirty_modified));
                            }
                            if p.dirty_untracked > 0 {
                                muted_tag(ui, pal, &format!("{} untracked", p.dirty_untracked));
                            }
                        }
                        if p.ahead > 0 {
                            dot_badge(ui, &format!("{} unpushed", p.ahead), pal.alert, pal.alert_bg);
                        }
                        if p.behind > 0 {
                            dot_badge(ui, &format!("{} behind", p.behind), pal.warn, pal.warn_bg);
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        if icon_label_btn_enabled(ui, pal, Icon::Status, "status", BtnStyle::Secondary, git_enabled, "Run `git status -sb`") {
                            self.run_git_async(&p, "git status", vec!["status".into(), "-sb".into()], false);
                        }
                        if icon_label_btn_enabled(ui, pal, Icon::Diff, "diff", BtnStyle::Secondary, git_enabled, "Run `git diff --stat`") {
                            self.run_git_async(&p, "git diff --stat", vec!["diff".into(), "--stat".into()], false);
                        }
                        if p.remote_url.is_some() && p.ahead > 0 {
                            let label = format!("Push ({})", p.ahead);
                            if icon_label_btn_enabled(ui, pal, Icon::Upload, &label, BtnStyle::Danger, git_enabled, "Push local commits to remote") {
                                self.run_git_async(&p, "git push", vec!["push".into()], true);
                            }
                        }
                        if p.remote_url.is_some() && p.behind > 0 {
                            let label = format!("Pull ({})", p.behind);
                            if icon_label_btn_enabled(ui, pal, Icon::Download, &label, BtnStyle::Secondary, git_enabled, "Pull incoming commits from remote") {
                                self.run_git_async(&p, "git pull", vec!["pull".into()], true);
                            }
                        }
                    });
                } else {
                    ui.label(
                        egui::RichText::new("This folder is not a git repository yet. Initialize one here for version tracking.")
                            .font(FontId::new(12.5, ui_font()))
                            .color(pal.ink2),
                    );
                    ui.add_space(10.0);
                    if icon_label_btn_enabled(ui, pal, Icon::GitBranch, "Initialize git", BtnStyle::Secondary, git_enabled, "Run `git init`") {
                        self.run_git_async(&p, "git init", vec!["init".into()], true);
                    }
                }

                let mut dismiss = false;
                if let Some(out) = &self.cmd_output
                    && out.project == p.name
                {
                        ui.add_space(12.0);
                        Frame::NONE
                            .fill(pal.code_bg)
                            .stroke(Stroke::new(1.0, pal.line))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::ZERO)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(ui.available_width());
                                    Frame::NONE
                                        .fill(pal.code_hdr)
                                        .corner_radius(CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 })
                                        .inner_margin(Margin::symmetric(12, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                let dot = if out.ok { Color32::from_rgb(166, 227, 161) } else { Color32::from_rgb(243, 139, 168) };
                                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                                ui.painter().circle_filled(dr.center(), 3.5, dot);
                                                ui.label(
                                                    egui::RichText::new(format!("$ {}", out.title))
                                                        .font(FontId::new(11.5, mono()))
                                                        .color(pal.code_fg),
                                                );
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    let (cr, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                                                    if resp.hovered() {
                                                        ui.painter().rect_filled(cr, CornerRadius::same(4), Color32::from_white_alpha(20));
                                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                                    }
                                                    icons::draw(ui.painter(), Rect::from_center_size(cr.center(), Vec2::splat(10.0)), Icon::Close, pal.code_fg);
                                                    if resp.clicked() {
                                                        dismiss = true;
                                                    }
                                                });
                                            });
                                        });
                                    Frame::NONE.inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
                                        let body: String = out.body.lines().take(18).collect::<Vec<_>>().join("\n");
                                        ui.label(egui::RichText::new(body).font(FontId::new(11.5, mono())).color(pal.code_fg));
                                    });
                                });
                            });
                }
                if dismiss {
                    self.cmd_output = None;
                }
            });
            ui.add_space(14.0);

            // ---- Next step & tasks ----
            card(ui, pal, "Next step & tasks", |ui| {
                ui.label(egui::RichText::new("Quick note in repodeck.toml").font(FontId::new(11.5, ui_semi())).color(pal.ink3));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let nw = (ui.available_width() - 96.0).max(120.0);
                    let enter = framed_input(ui, pal, "note-input", nw, &mut self.note_draft, "e.g. Finish results section and push");
                    if icon_label_btn(ui, pal, Icon::Check, "Save", BtnStyle::Secondary, "Save next step in repodeck.toml") || enter {
                        let trimmed = self.note_draft.trim().to_string();
                        let res = if trimmed.is_empty() {
                            config::upsert_project_field(&p.name, "next", None)
                        } else {
                            let q = config::quote_toml_string(&trimmed);
                            config::upsert_project_field(&p.name, "next", Some(&q))
                        };
                        match res {
                            Ok(()) => {
                                self.set_toast("Saved note to repodeck.toml", true);
                                self.rescan();
                            }
                            Err(e) => self.set_toast(e, false),
                        }
                    }
                });

                ui.add_space(12.0);
                if !self.tasks.is_empty() {
                    let done_n = self.tasks.iter().filter(|t| t.done).count();
                    let total_n = self.tasks.len();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Tasks in NEXT.md · {done_n}/{total_n}"))
                                .font(FontId::new(11.5, ui_semi()))
                                .color(pal.ink3),
                        );
                        ui.add_space(8.0);
                        let bw = 120.0;
                        let (tr, _) = ui.allocate_exact_size(Vec2::new(bw, 5.0), Sense::hover());
                        ui.painter().rect_filled(tr, CornerRadius::same(3), pal.track);
                        let frac = done_n as f32 / total_n.max(1) as f32;
                        ui.painter().rect_filled(Rect::from_min_size(tr.min, Vec2::new(bw * frac, 5.0)), CornerRadius::same(3), pal.ok);
                    });
                    ui.add_space(6.0);
                    let mut toggled: Option<(usize, bool)> = None;
                    for item in &mut self.tasks {
                        if custom_checkbox(ui, pal, item.done, &item.text) {
                            item.done = !item.done;
                            toggled = Some((item.line_index, item.done));
                        }
                    }
                    if let Some((line_idx, chk)) = toggled {
                        match ops::toggle_task(&p.path, line_idx, chk) {
                            Ok(()) => {
                                self.set_toast("Updated task in NEXT.md", true);
                                self.rescan();
                            }
                            Err(e) => {
                                self.tasks = ops::load_tasks(&p.path);
                                self.set_toast(e, false);
                            }
                        }
                    }
                } else {
                    ui.label(
                        egui::RichText::new("No checklist in NEXT.md yet.")
                            .font(FontId::new(12.5, ui_font()))
                            .color(pal.ink3),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let tw = (ui.available_width() - 96.0).max(120.0);
                    let enter = framed_input(ui, pal, "task-input", tw, &mut self.new_task, "Add a task to NEXT.md…");
                    if icon_label_btn(ui, pal, Icon::Plus, "Add", BtnStyle::Secondary, "Append task to NEXT.md") || enter {
                        let txt = self.new_task.trim().to_string();
                        if !txt.is_empty() {
                            match ops::add_task(&p.path, &txt) {
                                Ok(()) => {
                                    self.new_task.clear();
                                    self.tasks = ops::load_tasks(&p.path);
                                    self.set_toast("Added task to NEXT.md", true);
                                    self.rescan();
                                }
                                Err(e) => self.set_toast(e, false),
                            }
                        }
                    }
                });
            });
            ui.add_space(14.0);

            // ---- Cadence & Triage ----
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let half = (ui.available_width() - 12.0) * 0.5;
                ui.allocate_ui_with_layout(Vec2::new(half, 118.0), Layout::top_down(Align::Min), |ui| {
                    card(ui, pal, "Cadence · 12 weeks", |ui| {
                        let data: Vec<u32> = p.weekly.iter().map(|v| *v as u32).collect();
                        let tot: u32 = data.iter().sum();
                        let last_w = data.last().copied().unwrap_or(0);
                        ui.label(
                            egui::RichText::new(format!("{tot} total commits · {last_w} this week"))
                                .font(FontId::new(12.0, ui_font()))
                                .color(pal.ink2),
                        );
                        ui.add_space(8.0);
                        let (cr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::hover());
                        if !data.is_empty() {
                            let step = (cr.width() / data.len() as f32).floor().max(7.0);
                            bars(ui.painter(), pal, cr, &data, (step - 3.5).max(3.5), 3.5);
                        } else {
                            ui.painter().text(cr.left_center(), Align2::LEFT_CENTER, "No git history", FontId::new(12.0, ui_font()), pal.ink3);
                        }
                    });
                });
                ui.allocate_ui_with_layout(Vec2::new(half, 118.0), Layout::top_down(Align::Min), |ui| {
                    card(ui, pal, "Quick triage", |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(7.0, 7.0);
                            let (q_icon, q_label) = if p.quiet { (Icon::Bell, "Unmute") } else { (Icon::BellOff, "Mute") };
                            if icon_label_btn(ui, pal, q_icon, q_label, BtnStyle::Secondary, "Silence or re-enable alerts for this repo") {
                                let val = if p.quiet { None } else { Some("true") };
                                match config::upsert_project_field(&p.name, "quiet", val) {
                                    Ok(()) => {
                                        self.set_toast(if p.quiet { "Alerts re-enabled" } else { "Muted in repodeck.toml" }, true);
                                        self.rescan();
                                    }
                                    Err(e) => self.set_toast(e, false),
                                }
                            }
                            if !p.listed
                                && icon_label_btn(ui, pal, Icon::Check, "Track", BtnStyle::Secondary, "Register in repodeck.toml")
                            {
                                match config::ensure_project_listed(&p.name) {
                                    Ok(()) => {
                                        self.set_toast("Tracked in repodeck.toml", true);
                                        self.rescan();
                                    }
                                    Err(e) => self.set_toast(e, false),
                                }
                            }
                            let confirming = self.confirm_hide.as_deref() == Some(p.name.as_str());
                            let h_label = if confirming { "Confirm" } else { "Hide" };
                            let style = if confirming { BtnStyle::Danger } else { BtnStyle::Ghost };
                            if icon_label_btn(ui, pal, Icon::EyeOff, h_label, style, "Add ignore = true to repodeck.toml") {
                                if confirming {
                                    match config::upsert_project_field(&p.name, "ignore", Some("true")) {
                                        Ok(()) => {
                                            self.confirm_hide = None;
                                            self.set_toast(format!("Hidden {} in repodeck.toml", p.name), true);
                                            self.selected = None;
                                            self.rescan();
                                        }
                                        Err(e) => self.set_toast(e, false),
                                    }
                                } else {
                                    self.confirm_hide = Some(p.name.clone());
                                }
                            }
                        });
                    });
                });
            });

            // ---- Uncommitted files ----
            if !p.dirty_sample.is_empty() {
                ui.add_space(14.0);
                let total_d = p.dirty_modified + p.dirty_untracked;
                card(ui, pal, &format!("Uncommitted files · {total_d}"), |ui| {
                    for f in &p.dirty_sample {
                        ui.label(egui::RichText::new(f).font(FontId::new(11.5, mono())).color(pal.ink));
                    }
                    let extra = total_d.saturating_sub(p.dirty_sample.len() as u32);
                    if extra > 0 {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(format!("… and {extra} more files")).font(FontId::new(12.0, ui_font())).color(pal.ink3));
                    }
                });
            }

            // ---- Recent commits ----
            if !p.recent_commits.is_empty() {
                ui.add_space(14.0);
                card(ui, pal, "Recent commits", |ui| {
                    for c in &p.recent_commits {
                        let d = ((now - c.timestamp).max(0)) / 86_400;
                        let msg = if c.subject.is_empty() { "(no message)" } else { c.subject.as_str() };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            ui.label(egui::RichText::new(format!("{:>5}", age_text(d))).font(FontId::new(11.5, mono())).color(pal.ink3));
                            ui.label(egui::RichText::new(msg).font(FontId::new(12.5, ui_font())).color(pal.ink));
                        });
                    }
                });
            }
            ui.add_space(12.0);
        });
    }

    fn status_bar(&mut self, ui: &mut Ui, pal: Palette) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let now = scan::now_unix();
        let ago = (now - self.snapshot.generated_at).max(0);
        let updated = if self.scanning.load(Ordering::Relaxed) {
            "scanning…".to_string()
        } else if ago < 60 {
            "updated just now".to_string()
        } else {
            format!("{}m ago", ago / 60)
        };

        let (dot_col, left_txt, left_col) = if let Some(t) = &self.toast {
            let c = if t.ok { pal.ok } else { pal.alert };
            (c, t.text.clone(), c)
        } else {
            let c = if self.scanning.load(Ordering::Relaxed) { pal.warn } else { pal.ok };
            (c, format!("{}  ·  {}  ·  {} unlisted", today(), updated, self.snapshot.unlisted()), pal.ink3)
        };
        ui.painter().circle_filled(Pos2::new(r.left() + 18.0, r.center().y), 3.5, dot_col);
        ui.painter().text(Pos2::new(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, left_txt, FontId::new(12.0, ui_font()), left_col);

        let cfg_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: r.right() - 40.0, cy: r.center().y, icon: Icon::Sliders, active: false, danger_hover: false, tip: "Open repodeck.toml" },
        );
        if cfg_r.clicked() {
            let _ = ops::open_file(&config::config_path());
        }

        let pick_r = icon_win_btn(
            ui,
            pal,
            WinBtn { left: cfg_r.rect.left() - 34.0, cy: r.center().y, icon: Icon::Folder, active: false, danger_hover: false, tip: "Change watched root folder…" },
        );
        if pick_r.clicked() {
            self.pick_root_folder();
        }

        let hint = "↑↓ navigate  ·  Ctrl+F search  ·  Esc close";
        ui.painter().text(Pos2::new(pick_r.rect.left() - 14.0, r.center().y), Align2::RIGHT_CENTER, hint, FontId::new(12.0, ui_font()), pal.ink3);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnStyle {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

struct WinBtn<'a> {
    left: f32,
    cy: f32,
    icon: Icon,
    active: bool,
    danger_hover: bool,
    tip: &'a str,
}

fn icon_win_btn(ui: &mut Ui, pal: Palette, b: WinBtn<'_>) -> egui::Response {
    let rect = Rect::from_min_size(Pos2::new(b.left, b.cy - 14.0), Vec2::new(30.0, 28.0));
    let id = ui.scope_id().with(("wbtn", b.left.to_bits(), b.cy.to_bits()));
    let resp = ui.interact(rect, id, Sense::click()).on_hover_text(b.tip);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, b.tip));
    let pressed = resp.is_pointer_button_down_on();
    let draw_r = if pressed { rect.translate(Vec2::new(0.0, 0.5)) } else { rect };

    let (fill, fg) = if b.danger_hover && resp.hovered() {
        (if pressed { pal.alert_hover } else { pal.alert }, pal.alert_fg)
    } else if b.active {
        (if resp.hovered() { pal.active_soft } else { pal.accent_bg }, pal.accent)
    } else if resp.hovered() {
        (if pressed { pal.active_soft } else { pal.hover_soft }, pal.ink)
    } else {
        (Color32::TRANSPARENT, pal.ink2)
    };

    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(draw_r, CornerRadius::same(6), fill);
    }
    if b.active {
        ui.painter().rect_stroke(draw_r, CornerRadius::same(6), Stroke::new(1.0, pal.accent_ring), StrokeKind::Inside);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(draw_r, CornerRadius::same(6), Stroke::new(2.0, pal.ring_strong), StrokeKind::Outside);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    icons::draw(ui.painter(), Rect::from_center_size(draw_r.center(), Vec2::splat(14.0)), b.icon, fg);
    resp
}

fn icon_label_btn(ui: &mut Ui, pal: Palette, icon: Icon, label: &str, style: BtnStyle, tip: &str) -> bool {
    icon_label_btn_enabled(ui, pal, icon, label, style, true, tip)
}

fn icon_label_btn_enabled(
    ui: &mut Ui,
    pal: Palette,
    icon: Icon,
    label: &str,
    style: BtnStyle,
    enabled: bool,
    tip: &str,
) -> bool {
    let fg = if !enabled {
        pal.ink3
    } else {
        match style {
            BtnStyle::Primary => pal.accent_fg,
            BtnStyle::Danger => pal.alert_fg,
            BtnStyle::Secondary => pal.ink,
            BtnStyle::Ghost => pal.ink2,
        }
    };
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::new(12.5, ui_semi()), fg);
    let icon_s = 13.5;
    let gap = 7.0;
    let size = Vec2::new(11.0 + icon_s + gap + g.size().x + 12.0, 30.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(size, sense);
    let hover_tip = if enabled { tip } else { "Git command running…" };
    let resp = resp.on_hover_text(hover_tip);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let pressed = enabled && resp.is_pointer_button_down_on();
    let dr = if pressed { r.translate(Vec2::new(0.0, 0.6)) } else { r };

    if !enabled {
        ui.painter().rect_filled(dr, CornerRadius::same(6), pal.hover_soft);
        ui.painter().rect_stroke(dr, CornerRadius::same(6), Stroke::new(1.0, pal.line), StrokeKind::Inside);
    } else {
        match style {
            BtnStyle::Primary => {
                let bg = if resp.hovered() { pal.accent_hover } else { pal.accent };
                if !pal.dark {
                    ui.painter().add(pal.subtle_shadow().as_shape(dr, CornerRadius::same(6)));
                }
                ui.painter().rect_filled(dr, CornerRadius::same(6), bg);
            }
            BtnStyle::Danger => {
                let bg = if resp.hovered() { pal.alert_hover } else { pal.alert };
                if !pal.dark {
                    ui.painter().add(pal.subtle_shadow().as_shape(dr, CornerRadius::same(6)));
                }
                ui.painter().rect_filled(dr, CornerRadius::same(6), bg);
            }
            BtnStyle::Secondary => {
                let bg = if pressed { pal.active_soft } else if resp.hovered() { pal.btn_sec_hover } else { pal.btn_sec_bg };
                if !pal.dark {
                    ui.painter().add(pal.subtle_shadow().as_shape(dr, CornerRadius::same(6)));
                }
                ui.painter().rect_filled(dr, CornerRadius::same(6), bg);
                ui.painter().rect_stroke(
                    dr,
                    CornerRadius::same(6),
                    Stroke::new(1.0, if resp.hovered() { pal.ring_strong } else { pal.ring }),
                    StrokeKind::Inside,
                );
            }
            BtnStyle::Ghost => {
                if resp.hovered() {
                    ui.painter().rect_filled(dr, CornerRadius::same(6), pal.hover_soft);
                }
            }
        }
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(dr, CornerRadius::same(6), Stroke::new(2.0, pal.ring_strong), StrokeKind::Outside);
    }

    let ic_rect = Rect::from_center_size(Pos2::new(dr.left() + 11.0 + icon_s * 0.5, dr.center().y), Vec2::splat(icon_s));
    let text_col = if enabled && style == BtnStyle::Ghost && resp.hovered() { pal.ink } else { fg };
    icons::draw(ui.painter(), ic_rect, icon, text_col);
    ui.painter().galley(Pos2::new(ic_rect.right() + gap, dr.center().y - g.size().y * 0.5), g, text_col);

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

fn framed_input(ui: &mut Ui, pal: Palette, id_salt: &str, width: f32, text: &mut String, hint: &str) -> bool {
    let mut pressed_enter = false;
    let id = ui.scope_id().with(id_salt);
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    Frame::NONE
        .fill(pal.input_bg)
        .stroke(Stroke::new(if focused { 1.5 } else { 1.0 }, if focused { pal.accent } else { pal.ring }))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(80.0));
            let resp = ui.add_sized(
                Vec2::new(ui.available_width(), 18.0),
                TextEdit::singleline(text)
                    .id(id)
                    .frame(Frame::NONE)
                    .text_color(pal.ink)
                    .hint_text(hint)
                    .font(FontId::new(13.0, ui_font())),
            );
            resp.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, hint));
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                pressed_enter = true;
            }
        });
    pressed_enter
}

fn custom_checkbox(ui: &mut Ui, pal: Palette, checked: bool, text: &str) -> bool {
    let width = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, checked, text));
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(5), pal.hover_soft);
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r, CornerRadius::same(5), Stroke::new(2.0, pal.ring_strong), StrokeKind::Outside);
    }
    let box_r = Rect::from_center_size(Pos2::new(r.left() + 10.0, r.center().y), Vec2::splat(15.0));
    if checked {
        ui.painter().rect_filled(box_r, CornerRadius::same(4), pal.accent);
        icons::draw(ui.painter(), Rect::from_center_size(box_r.center(), Vec2::splat(10.0)), Icon::Check, pal.accent_fg);
    } else {
        ui.painter().rect_filled(box_r, CornerRadius::same(4), pal.input_bg);
        ui.painter().rect_stroke(
            box_r,
            CornerRadius::same(4),
            Stroke::new(1.2, if resp.hovered() { pal.accent } else { pal.ring_strong }),
            StrokeKind::Inside,
        );
    }
    let col = if checked { pal.ink3 } else { pal.ink };
    let tx = box_r.right() + 9.0;
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::new(12.5, ui_font()), col);
    job.wrap.max_width = (r.right() - tx - 6.0).max(40.0);
    job.wrap.max_rows = 1;
    let g = ui.painter().layout_job(job);
    let ty = r.center().y - g.size().y * 0.5;
    ui.painter().galley(Pos2::new(tx, ty), g.clone(), col);
    if checked {
        ui.painter().line_segment(
            [Pos2::new(tx, r.center().y), Pos2::new(tx + g.size().x, r.center().y)],
            Stroke::new(1.0, pal.ink3),
        );
    }
    resp.clicked()
}

fn card(ui: &mut Ui, pal: Palette, title: &str, body: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(CornerRadius::same(10))
        .shadow(pal.card_shadow())
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(title).font(FontId::new(13.5, ui_semi())).color(pal.ink));
                ui.add_space(6.0);
                body(ui);
            });
        });
}

fn dot_badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::new(11.5, ui_semi()), fg);
    let size = Vec2::new(g.size().x + 22.0, 22.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(11), bg);
    ui.painter().circle_filled(Pos2::new(r.left() + 9.0, r.center().y), 3.0, fg);
    ui.painter().galley(Pos2::new(r.left() + 16.0, r.center().y - g.size().y * 0.5), g, fg);
}

fn muted_tag(ui: &mut Ui, pal: Palette, text: &str) {
    let g = ui.painter().layout_no_wrap(text.to_string(), FontId::new(11.0, ui_semi()), pal.ink2);
    let size = Vec2::new(g.size().x + 14.0, 22.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(11), pal.hover_soft);
    ui.painter().galley(r.center() - g.size() * 0.5, g, pal.ink2);
}

fn small_chip(ui: &mut Ui, pal: Palette, label: &str, active: bool, is_alert: bool) -> egui::Response {
    let fg = if active {
        if is_alert { pal.alert_fg } else { pal.accent_fg }
    } else if is_alert {
        pal.alert
    } else {
        pal.ink2
    };
    let g = ui.painter().layout_no_wrap(label.to_string(), FontId::new(12.0, ui_med()), fg);
    let size = Vec2::new(g.size().x + 14.0, 24.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, active, label));
    let fill = if active {
        if is_alert { pal.alert } else { pal.accent }
    } else if resp.hovered() {
        pal.btn_sec_hover
    } else {
        pal.card_bg
    };
    ui.painter().rect_filled(r, CornerRadius::same(6), fill);
    if !active {
        ui.painter().rect_stroke(
            r,
            CornerRadius::same(6),
            Stroke::new(1.0, if resp.hovered() { pal.ring_strong } else { pal.line }),
            StrokeKind::Inside,
        );
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r, CornerRadius::same(6), Stroke::new(2.0, pal.ring_strong), StrokeKind::Outside);
    }
    ui.painter().galley(r.center() - g.size() * 0.5, g, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn kpi_card(ui: &mut Ui, pal: Palette, width: f32, value: &str, label: &str, val_col: Color32, selected: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 54.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, format!("{value} {label}")));
    let fill = if resp.hovered() { pal.btn_sec_hover } else { pal.card_bg };
    if !pal.dark {
        ui.painter().add(pal.subtle_shadow().as_shape(r, CornerRadius::same(8)));
    }
    ui.painter().rect_filled(r, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(
        r,
        CornerRadius::same(8),
        Stroke::new(1.0, if selected { pal.accent } else if resp.hovered() { pal.ring_strong } else { pal.line }),
        StrokeKind::Inside,
    );
    ui.painter().text(Pos2::new(r.left() + 11.0, r.top() + 8.0), Align2::LEFT_TOP, value, FontId::new(22.0, display()), val_col);
    ui.painter().text(Pos2::new(r.left() + 11.0, r.bottom() - 7.0), Align2::LEFT_BOTTOM, label, FontId::new(11.5, ui_med()), pal.ink3);
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::new(r.left() + 11.0, r.bottom() - 2.5), Vec2::new(24.0, 2.5)),
            CornerRadius::same(1),
            val_col,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn left_row(ui: &mut Ui, pal: Palette, p: &Project, selected: bool) -> bool {
    let width = ui.available_width();
    let h = 56.0;
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &p.name));
    let resp = if p.name.len() > 26 { resp.on_hover_text(&p.name) } else { resp };
    let painter = ui.painter();
    if selected {
        if !pal.dark {
            painter.add(pal.subtle_shadow().as_shape(r, CornerRadius::same(7)));
        }
        painter.rect_filled(r, CornerRadius::same(7), pal.sel_bg);
        painter.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, pal.ring), StrokeKind::Inside);
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(r.left() + 3.0, r.top() + 11.0), Vec2::new(3.0, h - 22.0)),
            CornerRadius::same(2),
            pal.accent,
        );
    } else if resp.hovered() {
        painter.rect_filled(r, CornerRadius::same(7), pal.hover_soft);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    marker(painter, pal, Pos2::new(r.left() + 18.0, r.top() + 20.0), p.class, p.class == Class::Dormant);
    let max_name_w = width - 92.0;
    let mut name_job = egui::text::LayoutJob::simple_singleline(
        p.name.clone(),
        FontId::new(13.5, ui_semi()),
        if p.class == Class::Dormant && !selected { pal.ink2 } else { pal.ink },
    );
    name_job.wrap.max_width = max_name_w;
    name_job.wrap.max_rows = 1;
    let ng = painter.layout_job(name_job);
    painter.galley(Pos2::new(r.left() + 31.0, r.top() + 10.0), ng, pal.ink);

    painter.text(
        Pos2::new(r.right() - 10.0, r.top() + 19.0),
        Align2::RIGHT_CENTER,
        age_text(p.age_days),
        FontId::new(11.5, mono()),
        pal.ink3,
    );

    let mut sub = egui::text::LayoutJob::default();
    sub.wrap.max_width = width - 42.0;
    sub.wrap.max_rows = 1;
    if !p.alerts.is_empty() {
        let txt: Vec<String> = p.alerts.iter().map(|a| a.text()).collect();
        sub.append(&txt.join(" · "), 0.0, egui::TextFormat { font_id: FontId::new(12.0, ui_font()), color: pal.alert, ..Default::default() });
    } else if let Some((d, t)) = p.progress {
        sub.append(&format!("{d}/{t} tasks"), 0.0, egui::TextFormat { font_id: FontId::new(12.0, mono()), color: pal.ok, ..Default::default() });
    } else if let Some(n) = &p.next {
        sub.append(n, 0.0, egui::TextFormat { font_id: FontId::new(12.0, ui_font()), color: pal.ink2, ..Default::default() });
    } else if let Some(s) = &p.subject {
        sub.append(s, 0.0, egui::TextFormat { font_id: FontId::new(12.0, ui_font()), color: pal.ink3, ..Default::default() });
    } else {
        sub.append("no notes", 0.0, egui::TextFormat { font_id: FontId::new(12.0, ui_font()), color: pal.ink3, ..Default::default() });
    }
    let sg = painter.layout_job(sub);
    painter.galley(Pos2::new(r.left() + 31.0, r.top() + 31.0), sg, pal.ink2);
    resp.clicked()
}

fn bars(p: &Painter, pal: Palette, rect: Rect, data: &[u32], bar_w: f32, gap: f32) {
    let max = data.iter().copied().max().unwrap_or(0).max(1) as f32;
    let n = data.len() as f32;
    let step = bar_w + gap;
    let x0 = rect.right() - (n * step - gap);
    for (i, v) in data.iter().enumerate() {
        let x = x0 + i as f32 * step;
        let last = i + 1 == data.len();
        if *v == 0 {
            p.rect_filled(Rect::from_min_size(Pos2::new(x, rect.bottom() - 2.0), Vec2::new(bar_w, 2.0)), CornerRadius::same(1), pal.track);
        } else {
            let h = (rect.height() * (*v as f32 / max)).max(4.0);
            let r = Rect::from_min_size(Pos2::new(x, rect.bottom() - h), Vec2::new(bar_w, h));
            p.rect_filled(
                r,
                CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 },
                if last { pal.accent } else { pal.bar_muted },
            );
        }
    }
}

fn marker(p: &Painter, pal: Palette, c: Pos2, class: Class, dim: bool) {
    let r = 4.2;
    match class {
        Class::Active => {
            p.circle_filled(c, r, if dim { pal.ink2 } else { pal.ok });
        }
        Class::Stalled => {
            p.circle_stroke(c, r - 0.5, Stroke::new(1.2, pal.warn));
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / 16.0);
                    Pos2::new(c.x + (r - 0.5) * a.cos(), c.y + (r - 0.5) * a.sin())
                })
                .collect();
            p.add(Shape::convex_polygon(pts, pal.warn, Stroke::NONE));
        }
        Class::Dormant => {
            p.circle_stroke(c, r - 0.5, Stroke::new(1.2, pal.ink3));
        }
    }
}

fn today() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{}, {} {}",
        DAYS[(st.wDayOfWeek as usize) % 7],
        MONTHS[(st.wMonth as usize).saturating_sub(1) % 12],
        st.wDay
    )
}
