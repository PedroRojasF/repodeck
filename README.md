# RepoDeck

[![CI](https://github.com/PedroRojasF/repodeck/actions/workflows/ci.yml/badge.svg)](https://github.com/PedroRojasF/repodeck/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-CBA6F7.svg)](LICENSE)

A lightweight, native Rust mission control for your local repositories — built with `egui` and
`tray-icon`, styled with **Catppuccin Mocha & Latte** and **Geist**, with zero Electron or WebView
overhead (~4.5 MB single GUI binary, ~14 MB resident tray).

RepoDeck watches one or more project folders on disk, surfaces uncommitted work, unpushed commits,
and unbacked-up repositories in a prioritized queue, and lets you act on them directly.

![RepoDeck in Catppuccin Mocha](assets/screenshots/repodeck-mocha.png)

<details>
<summary>Catppuccin Latte (light theme)</summary>

![RepoDeck in Catppuccin Latte](assets/screenshots/repodeck-latte.png)

</details>

## Features

- **Tiny resident tray (`repodeck-tray`):** runs quietly in the background without a GPU context,
  scans every 5 minutes, and flags the tray icon when active or stalled repositories need attention.
- **Two-column mission control panel:**
  - **Left rail:** segmented views (`Today`, `All`, `Risks`, `Activity`), live search (`Ctrl+F`),
    clickable KPIs, quick filters, and a keyboard-navigable (`↑`/`↓`) priority queue.
  - **Right inspector:** one-click launchers (configurable editor, terminal, File Explorer, web
    remote), live async Git control (`git status`, `git diff --stat`, `git push`, `git pull`,
    `git init`) with an embedded output console, inline `repodeck.toml` notes, interactive
    `NEXT.md` checklists, 12-week commit cadence bars, and one-click triage (`Mute`, `Track`, `Hide`).
- **Catppuccin Mocha & Latte + Geist:** official Catppuccin themes with an instant Sun/Moon toggle,
  WCAG AA contrast in both schemes, custom vector icons, and Windows reduced-motion support.
- **CLI included (`repodeck`):** inspect every repository from the terminal or pipe structured JSON.

## Install (Windows 11)

### Option 1 — Download a release binary

1. Download `repodeck-v0.1.0-windows-x86_64.zip` from [GitHub Releases](https://github.com/PedroRojasF/repodeck/releases).
2. Extract it anywhere and double-click `repodeck-tray.exe` (or `launch.bat`).
3. On first run, if your projects live outside `~/projects` / `~/code` / `~/dev`, click **Choose folder…** to pick your root directory.
4. *(Optional)* Run `.\repodeck.exe shortcut` to add **RepoDeck** to Windows Start Menu / Search, and `.\repodeck.exe autostart on` to launch quietly on sign-in.

> **Windows SmartScreen note:** Release binaries are not yet Authenticode-signed, so Windows may
> show a SmartScreen prompt on first launch (*More info → Run anyway*). You can verify the archive
> against `SHA256SUMS.txt` or build directly from source below.

### Option 2 — Build from source

Requires Rust (stable) with the MSVC toolchain and `git` on `PATH`:

```powershell
git clone https://github.com/PedroRojasF/repodeck.git
cd repodeck
cargo build --release

# Launch the tray and mission control window
.\target\release\repodeck-tray.exe
```

## CLI commands

```powershell
repodeck scan              # Print status table to stdout
repodeck scan --json       # Print structured JSON snapshot
repodeck init [DIR]        # Generate repodeck.toml from existing folders
repodeck shortcut [on|off] # Add or remove RepoDeck in Windows Start Menu / Search
repodeck autostart on|off  # Launch repodeck-tray silently on Windows sign-in
repodeck config            # Print path to repodeck.toml
```

## How repositories are classified

| Status  | Rule (days since last activity)          | Indicator   |
|---------|------------------------------------------|-------------|
| Active  | `<= active_days` (default 14)            | Filled      |
| Stalled | `active_days + 1 .. dormant_days` (15–45)| Half-filled |
| Dormant | `> dormant_days` (default 45)            | Hollow      |

**Activity** is the newest timestamp between the latest git commit and the latest uncommitted file
edit (or the newest top-level file modification for non-git folders).

**Alerts** (only active & stalled repos count toward the tray badge so it stays actionable):
- `N uncommitted`: at least `dirty_threshold` modified or untracked files.
- `no git remote`: git repository with no configured remote.
- `N unpushed commits`: local branch is ahead of its upstream remote.
- `no git`: active or stalled folder not initialized with git.

## `NEXT.md` task lists

Drop a `NEXT.md` file inside any project (or add tasks right inside RepoDeck) to track progress
with interactive checkboxes:

```markdown
# Next steps
- [x] Build workspace scanner
- [ ] Add multi-root configuration
- [ ] Publish v0.1 release
```

## Configuration (`repodeck.toml`)

Stored at `%APPDATA%\repodeck\repodeck.toml` (override with `REPODECK_CONFIG`):

```toml
root = "C:/Users/you/projects"
# roots = ["C:/Users/you/projects", "C:/Users/you/work"]  # optional: watch multiple folders
editor = "code"                                            # code, cursor, zed, windsurf, ...
terminal = "powershell"                                    # powershell, pwsh, wt, cmd
active_days = 14
dormant_days = 45
no_remote_days = 120
dirty_threshold = 10
scan_minutes = 5
ignore = ["scratch", "tmp"]

[projects."my-project"]
next = "Finalize benchmarks"

[projects."experiments"]
quiet = true                                               # visible, never raises alerts

[projects."old-scratch"]
ignore = true                                              # hidden from RepoDeck
```

## Architecture & notes

- See [ARCHITECTURE.md](ARCHITECTURE.md) for the two-process model and module map.
- Uses system `git` directly (no `libgit2`), running subcommands without console popups.
- Single-instance safe: re-launching `repodeck-tray` restores and focuses the existing window.
- Currently targets Windows 11.

## License

MIT — see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
