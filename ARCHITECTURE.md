# Architecture

RepoDeck is designed around a **two-process split** so background monitoring stays near-zero cost
(~14 MB RAM, no GPU context) while the mission-control UI opens on demand with full native
responsiveness.

## Process model

1. **Resident tray (`repodeck-tray.exe`)** — [`src/tray.rs`](src/tray.rs)
   - Enforces a single instance via the Win32 named mutex `Local\RepoDeckTray`.
   - Runs a lightweight background worker thread that scans all configured roots every
     `scan_minutes`, writes the snapshot to `%LOCALAPPDATA%\repodeck\snapshot.json`, and updates
     the system tray icon badge and tooltip.
   - Loads zero GUI/OpenGL libraries.

2. **Mission control panel (`repodeck-tray.exe --panel`)** — [`src/panel.rs`](src/panel.rs)
   - Spawned as an independent child process only while open; exits cleanly when closed.
   - Enforces a single panel instance (`Local\RepoDeckPanel`). Re-launching RepoDeck restores and
     focuses an existing window (`focus_existing()`).
   - Built on `eframe` / `egui` (`glow` backend), embedding static **Geist** and **Geist Mono**
     fonts and drawing all icons procedurally via `egui::Painter`.
   - Reads the cached `snapshot.json` immediately on open and polls for updates (backing off to 10s
     when minimized).

3. **CLI (`repodeck.exe`)** — [`src/main.rs`](src/main.rs)
   - Shares the exact same `config`, `scan`, `model`, and `init` modules as the tray and panel.
   - Provides `scan [--json]`, `init [DIR]`, `autostart on|off`, and `config`.

## Module map

| Module | Responsibility |
| --- | --- |
| [`src/config.rs`](src/config.rs) | Loads `%APPDATA%\repodeck\repodeck.toml`, supports `root` / `roots`, configurable `editor` and `terminal`, comment-preserving TOML section updates (`upsert_project_field`), and one-time legacy config migration. |
| [`src/scan.rs`](src/scan.rs) | 8-worker scoped-thread scanner invoking system `git` without console windows (`CREATE_NO_WINDOW`) to collect status, dirty file samples, ahead/behind counts, remote URLs, recent commits, 12-week cadence, and `NEXT.md` checklists. |
| [`src/model.rs`](src/model.rs) | Serializable `Snapshot`, `Project`, `Class`, `Alert`, `ActivityKind`, `CommitInfo`, and urgency/age helpers. |
| [`src/ops.rs`](src/ops.rs) | Non-blocking git actions (`status`, `diff`, `push`, `pull`, `init`), editor/terminal/folder/remote launchers, and in-place `NEXT.md` checkbox reading and editing. |
| [`src/icons.rs`](src/icons.rs) | Unified geometric vector icon set and themed RepoDeck mark painted directly with `egui::Painter`. |
| [`src/panel.rs`](src/panel.rs) | Two-column mission control UI, Catppuccin Mocha & Latte palettes, keyboard navigation, AccessKit roles, reduced-motion detection, and persisted window state. |
| [`src/tray.rs`](src/tray.rs) | Win32 message loop, tray icon synthesis, context menu, and panel lifecycle. |
| [`src/init.rs`](src/init.rs) | Generates a commented starter `repodeck.toml` from existing workspace directories. |

## Data locations

- **Config:** `%APPDATA%\repodeck\repodeck.toml` (override via `REPODECK_CONFIG`)
- **Runtime state:** `%LOCALAPPDATA%\repodeck\` (`snapshot.json`, `panel_state.json`,
  `panel_closed_ms`, `error.log`)
