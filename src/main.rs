//! `repodeck`: command-line interface for RepoDeck.

use repodeck::config::{self, Config};
use repodeck::model::{age_text, Class, Snapshot};
use repodeck::{init, scan};
use std::process::{Command, ExitCode};

const HELP: &str = "\
repodeck — mission control for your local repositories

USAGE
  repodeck scan [--json]     Scan workspaces and print project status
  repodeck init [DIR]        Generate repodeck.toml from existing folders
  repodeck shortcut [on|off] Add or remove the Windows Start Menu shortcut
  repodeck autostart on|off  Toggle launching repodeck-tray at Windows sign-in
  repodeck config            Print the path to repodeck.toml

The system tray & GUI panel live in `repodeck-tray`.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let result = match cmd {
        "scan" => cmd_scan(args.iter().any(|a| a == "--json")),
        "init" => cmd_init(args.get(1).map(String::as_str)),
        "shortcut" => cmd_shortcut(args.get(1).map(String::as_str)),
        "autostart" => cmd_autostart(args.get(1).map(String::as_str)),
        "config" => {
            println!("{}", config::config_path().display());
            Ok(())
        }
        _ => {
            print!("{HELP}");
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_scan(json: bool) -> Result<(), String> {
    let cfg = Config::load()?;
    let snap = scan::scan(&cfg);
    if json {
        println!("{}", serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())?);
    } else {
        print_table(&snap);
    }
    Ok(())
}

fn print_table(snap: &Snapshot) {
    for (label, class) in [("ACTIVE", Class::Active), ("STALLED", Class::Stalled), ("DORMANT", Class::Dormant)] {
        let items: Vec<_> = snap.of_class(class).collect();
        println!("\n{label} ({})", items.len());
        for p in items {
            let alerts: Vec<String> = p.alerts.iter().map(|a| a.text()).collect();
            let tail = match (&p.next, alerts.is_empty()) {
                (Some(n), true) => n.clone(),
                (Some(n), false) => format!("{n}  [{}]", alerts.join(", ")),
                (None, false) => format!("[{}]", alerts.join(", ")),
                (None, true) => String::new(),
            };
            println!("  {:<44} {:>6}  {}", truncate(&p.name, 44), age_text(p.age_days), tail);
        }
    }
    println!(
        "\n{} projects · {} with alerts · {} unlisted",
        snap.projects.len(),
        snap.alert_count(),
        snap.unlisted()
    );
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

fn cmd_init(root: Option<&str>) -> Result<(), String> {
    let root = match root {
        Some(r) => r.to_string(),
        None => std::env::current_dir()
            .ok()
            .and_then(|d| d.parent().map(|p| p.to_string_lossy().into_owned()))
            .ok_or("could not infer root directory; pass it explicitly")?,
    };
    let (path, n) = init::create(&root)?;
    println!("Created {} with {n} projects.", path.display());
    Ok(())
}

fn cmd_shortcut(mode: Option<&str>) -> Result<(), String> {
    let appdata = std::env::var_os("APPDATA").ok_or("APPDATA is not set")?;
    let lnk = std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\RepoDeck.lnk");
    match mode.unwrap_or("on") {
        "on" => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("repodeck-tray.exe");
            if !exe.exists() {
                return Err(format!("could not find {}", exe.display()));
            }
            let dir = exe.parent().ok_or("could not determine executable directory")?;
            let icon = [dir.join("assets/icon.ico"), dir.join("../../assets/icon.ico")]
                .into_iter()
                .find(|p| p.exists());
            let esc = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
            let mut ps = format!(
                "$w=New-Object -ComObject WScript.Shell; $s=$w.CreateShortcut('{}'); \
                 $s.TargetPath='{}'; $s.WorkingDirectory='{}'; \
                 $s.Description='RepoDeck - Mission control for your local repositories'; ",
                esc(&lnk),
                esc(&exe),
                esc(dir)
            );
            if let Some(ico) = icon {
                ps.push_str(&format!("$s.IconLocation='{},0'; ", esc(&ico)));
            }
            ps.push_str("$s.Save()");
            let out = Command::new("powershell")
                .args(["-NoProfile", "-Command", &ps])
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                println!("Start Menu shortcut created: {}", lnk.display());
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        }
        "off" => {
            if lnk.exists() {
                std::fs::remove_file(&lnk).map_err(|e| e.to_string())?;
                println!("Start Menu shortcut removed.");
            } else {
                println!("No Start Menu shortcut found.");
            }
            Ok(())
        }
        _ => Err("usage: repodeck shortcut [on|off]".into()),
    }
}

fn cmd_autostart(mode: Option<&str>) -> Result<(), String> {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "RepoDeck";
    match mode {
        Some("on") => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("repodeck-tray.exe");
            if !exe.exists() {
                return Err(format!("could not find {}", exe.display()));
            }
            let value = format!("\"{}\" --background", exe.display());
            run_reg(&["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d", &value, "/f"])?;
            println!("Windows autostart enabled: {value}");
            Ok(())
        }
        Some("off") => {
            run_reg(&["delete", KEY, "/v", NAME, "/f"])?;
            println!("Windows autostart disabled.");
            Ok(())
        }
        _ => Err("usage: repodeck autostart on|off".into()),
    }
}

fn run_reg(args: &[&str]) -> Result<(), String> {
    let st = Command::new("reg").args(args).output().map_err(|e| e.to_string())?;
    if st.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&st.stderr).trim().to_string())
    }
}
