# Changelog

All notable changes to RepoDeck are documented here.

## [0.1.0] - 2026-12-22

Initial open-source release of **RepoDeck**.

### Added
- Resident Windows system tray (`repodeck-tray`) with periodic parallel workspace scanning and alert badge.
- Two-column `egui` mission control panel (`Today`, `All`, `Risks`, `Activity`) with live search (`Ctrl+F`), clickable KPIs, quick filters, and keyboard navigation (`↑`/`↓`, `Esc`).
- Catppuccin **Mocha** (default) and **Latte** themes with instant Sun/Moon switcher, WCAG AA-verified contrast, and embedded **Geist** + **Geist Mono** typography.
- Custom geometric vector icon set (`src/icons.rs`) and multi-resolution `assets/icon.ico`.
- Live async Git control (`git status`, `git diff --stat`, `git push`, `git pull`, `git init`) with embedded output console and double-submit protection.
- Interactive `NEXT.md` checklists, inline `repodeck.toml` notes, and one-click triage (`Mute`, `Track`, `Hide`).
- Multi-root configuration (`roots = [...]`), native first-run Windows folder picker (`Choose folder…`), configurable `editor` and `terminal`, and `repodeck` CLI (`scan [--json]`, `init`, `shortcut [on|off]`, `autostart on|off`, `config`).
- Windows reduced-motion (`SPI_GETCLIENTAREAANIMATION`), AccessKit widget metadata, focus rings, and GitHub Actions CI + release packaging workflows.
