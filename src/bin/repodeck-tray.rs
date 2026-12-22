#![windows_subsystem = "windows"]

//! `repodeck-tray`: without arguments starts the resident tray and opens the panel;
//! `--background` starts silently (autostart); `--panel` opens only the panel window.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--panel") {
        repodeck::panel::run();
    } else {
        repodeck::tray::run(args.iter().any(|a| a == "--background"));
    }
}
