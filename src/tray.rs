//! Resident tray process: system tray icon, periodic background scanning, and panel launcher.
//!
//! Keeps memory usage tiny by running no GUI toolkit here; the panel lives in its own
//! `repodeck-tray --panel` process only while open.

use crate::config::{self, Config};
use crate::init;
use crate::model::{Class, Snapshot};
use crate::scan;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, ASFW_ANY, MSG,
    WM_APP, WM_QUIT,
};

const WM_SCAN_DONE: u32 = WM_APP + 1;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static PANEL: Mutex<Option<Child>> = Mutex::new(None);

/// `background`: silent startup (autostart). When false, opens or focuses the panel immediately.
pub fn run(background: bool) {
    let name: Vec<u16> = "Local\\RepoDeckTray\0".encode_utf16().collect();
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() {
        return;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !background && !crate::panel::focus_existing() {
            spawn_panel();
        }
        return;
    }

    // Load triggers automatic migration from legacy config if present.
    let _ = Config::load();
    if !config::config_path().exists() {
        let default_root = Config::default().root;
        if !default_root.is_empty() {
            let _ = init::create(&default_root);
        }
    }

    let main_thread = unsafe { GetCurrentThreadId() };
    let (refresh_tx, refresh_rx) = mpsc::channel::<()>();
    let latest: Arc<Mutex<Option<Snapshot>>> = Arc::new(Mutex::new(None));

    {
        let latest = Arc::clone(&latest);
        std::thread::spawn(move || loop {
            let cfg = Config::load().unwrap_or_default();
            let snap = scan::scan(&cfg);
            if let Ok(json) = serde_json::to_string(&snap) {
                let _ = std::fs::write(config::snapshot_path(), json);
            }
            *latest.lock().unwrap() = Some(snap);
            unsafe { PostThreadMessageW(main_thread, WM_SCAN_DONE, 0, 0) };
            match refresh_rx.recv_timeout(Duration::from_secs(cfg.scan_minutes.max(1) * 60)) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        });
    }

    let open_i = MenuItem::with_id("open", "Open RepoDeck", true, None);
    let refresh_i = MenuItem::with_id("refresh", "Refresh now", true, None);
    let edit_i = MenuItem::with_id("edit", "Edit repodeck.toml", true, None);
    let quit_i = MenuItem::with_id("quit", "Quit", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[&open_i, &refresh_i, &edit_i, &PredefinedMenuItem::separator(), &quit_i]);

    let tray: TrayIcon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_icon(make_icon(false))
        .with_tooltip("RepoDeck — scanning…")
        .build()
        .expect("could not create system tray icon");

    TrayIconEvent::set_event_handler(Some(|e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            toggle_panel();
        }
    }));
    let tx: Sender<()> = refresh_tx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| match e.id.0.as_str() {
        "open" => toggle_panel(),
        "refresh" => {
            let _ = tx.send(());
        }
        "edit" => {
            let _ = Command::new("cmd")
                .args(["/C", "start", ""])
                .arg(config::config_path())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        "quit" => unsafe {
            PostThreadMessageW(main_thread, WM_QUIT, 0, 0);
        },
        _ => {}
    })));

    if !background {
        *PANEL.lock().unwrap() = spawn_panel();
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        if msg.message == WM_SCAN_DONE {
            if let Some(snap) = latest.lock().unwrap().as_ref() {
                apply(&tray, snap);
            }
            continue;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if let Some(mut c) = PANEL.lock().unwrap().take() {
        let _ = c.kill();
    }
    unsafe { CloseHandle(mutex) };
}

fn apply(tray: &TrayIcon, snap: &Snapshot) {
    let alerts = snap.alert_count();
    let _ = tray.set_icon(Some(make_icon(alerts > 0)));
    let tip = format!(
        "RepoDeck — {} active · {} stalled · {} alerts",
        snap.of_class(Class::Active).count(),
        snap.of_class(Class::Stalled).count(),
        alerts
    );
    let _ = tray.set_tooltip(Some(tip));
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

fn toggle_panel() {
    let closed: u128 = std::fs::read_to_string(config::panel_closed_path())
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    if now_ms().saturating_sub(closed) < 400 {
        return;
    }
    let mut guard = PANEL.lock().unwrap();
    if let Some(child) = guard.as_mut()
        && matches!(child.try_wait(), Ok(None))
    {
        if crate::panel::is_existing_minimized() {
            crate::panel::focus_existing();
            return;
        }
        let _ = child.kill();
        *guard = None;
        return;
    }
    if crate::panel::focus_existing() {
        return;
    }
    *guard = spawn_panel();
}

fn spawn_panel() -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    Command::new(exe).arg("--panel").spawn().ok()
}

/// 32x32 procedural tray icon in Catppuccin Mocha tones (Red dot when alerts exist, Mauve otherwise).
fn make_icon(alert: bool) -> Icon {
    const N: usize = 32;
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
    let cover = |d: f32| (0.5 - d).clamp(0.0, 1.0);
    let rrect = |x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32| {
        let qx = (x - cx).abs() - (hw - r);
        let qy = (y - cy).abs() - (hh - r);
        (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
    };
    let base = [30.0, 30.0, 46.0];
    let ink = [205.0, 214.0, 244.0];
    let dot = if alert { [243.0, 139.0, 168.0] } else { [203.0, 166.0, 247.0] };
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = rrect(fx, fy, 16.0, 16.0, 13.5, 13.5, 6.0);
            over(&mut px, x, y, ink, cover(d));
            over(&mut px, x, y, base, cover(d + 2.0));
            for (row, hw, cx) in [(11.0, 6.5, 15.5), (16.0, 6.5, 15.5), (21.0, 4.5, 13.5)] {
                let b = rrect(fx, fy, cx, row, hw, 1.0, 1.0);
                over(&mut px, x, y, ink, cover(b));
            }
            if alert {
                let (dx, dy) = (fx - 24.5, fy - 7.5);
                let r = (dx * dx + dy * dy).sqrt();
                over(&mut px, x, y, base, cover(r - 6.8));
                over(&mut px, x, y, dot, cover(r - 5.0));
            }
        }
    }
    Icon::from_rgba(px, N as u32, N as u32).expect("invalid icon")
}
