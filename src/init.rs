//! Generates an initial `repodeck.toml` from existing folders in `root`.

use crate::config::{self, Config};
use crate::scan;
use std::path::PathBuf;

/// Writes `repodeck.toml` listing all current folders inside `root`.
/// Fails if the file already exists so your configuration is never overwritten.
pub fn create(root: &str) -> Result<(PathBuf, usize), String> {
    let path = config::config_path();
    if path.exists() {
        return Err(format!("{} already exists; edit it directly or remove it first", path.display()));
    }
    let root = root.replace('\\', "/");
    let cfg = Config { root: root.clone(), ..Config::default() };
    let snap = scan::scan(&cfg);

    let mut t = String::new();
    t.push_str("# RepoDeck — configuration\n");
    t.push_str("# Folders listed below count as tracked. New folders that appear later\n");
    t.push_str("# show up as \"unlisted\" until you mark or hide them.\n\n");
    t.push_str(&format!("root = \"{root}\"\n"));
    t.push_str("# roots = [\"C:/Users/you/projects\", \"C:/Users/you/work\"]   # optional: watch multiple folders\n");
    t.push_str("editor = \"code\"          # code, cursor, zed, windsurf, etc.\n");
    t.push_str("terminal = \"powershell\"  # powershell, pwsh, wt, cmd\n");
    t.push_str("active_days = 14         # up to here: Active\n");
    t.push_str("dormant_days = 45        # beyond here: Dormant\n");
    t.push_str("no_remote_days = 120     # stop backup alerts after this many idle days\n");
    t.push_str("dirty_threshold = 10     # uncommitted file threshold for alerts\n");
    t.push_str("scan_minutes = 5\n");
    t.push_str("ignore = []              # non-project folder names\n\n");
    t.push_str("# Next step: set here (next = \"...\") or in NEXT.md inside the project.\n");
    t.push_str("# ignore = true hides a folder; quiet = true keeps it visible without alerts.\n\n");
    let mut names: Vec<&str> = snap.projects.iter().map(|p| p.name.as_str()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    for n in names {
        t.push_str(&format!("[projects.\"{}\"]\n", n.replace('"', "\\\"")));
        t.push_str("# next = \"\"\n\n");
    }
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&path, t).map_err(|e| e.to_string())?;
    Ok((path, snap.projects.len()))
}
