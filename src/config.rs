//! Configuration (`repodeck.toml`) and runtime state paths.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ProjectCfg {
    /// One-line next step (used when the project has no `NEXT.md`).
    pub next: Option<String>,
    /// When true, RepoDeck hides the folder completely.
    pub ignore: bool,
    /// When true, the project is displayed but never raises alerts.
    pub quiet: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Primary folder containing your projects (used if `roots` is empty).
    pub root: String,
    /// Optional list of multiple root folders to watch.
    pub roots: Vec<String>,
    /// Editor command launched by the primary action button (`code`, `cursor`, `zed`, etc.).
    pub editor: String,
    /// Terminal shell/app launched by the Terminal button (`powershell`, `pwsh`, `wt`, `cmd`).
    pub terminal: String,
    /// Days since last activity to classify a project as Active.
    pub active_days: i64,
    /// Days since last activity before a project becomes Dormant.
    pub dormant_days: i64,
    /// After this many inactive days, backup alerts stop firing.
    pub no_remote_days: i64,
    /// Minimum number of uncommitted files required to raise a dirty alert.
    pub dirty_threshold: u32,
    /// Background scan interval in minutes.
    pub scan_minutes: u64,
    /// Folder names to exclude globally.
    pub ignore: Vec<String>,
    pub projects: BTreeMap<String, ProjectCfg>,
}

fn detect_default_root() -> String {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let base = PathBuf::from(&home);
        for candidate in ["projects", "Projects", "code", "Code", "dev", "src", "repos", "workspace"] {
            let p = base.join(candidate);
            if p.is_dir() {
                return p.to_string_lossy().replace('\\', "/");
            }
        }
    }
    // Never scan the raw user home directory (Desktop/Documents/Downloads/Pictures).
    String::new()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root: detect_default_root(),
            roots: vec![],
            editor: "code".into(),
            terminal: "powershell".into(),
            active_days: 14,
            dormant_days: 45,
            no_remote_days: 120,
            dirty_threshold: 10,
            scan_minutes: 5,
            ignore: vec![],
            projects: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Config, String> {
        maybe_migrate_legacy_config();
        let path = config_path();
        if !path.exists() {
            return Ok(Config::default());
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Returns every configured root folder (`roots` when set, otherwise `[root]` if non-empty).
    pub fn all_roots(&self) -> Vec<String> {
        if !self.roots.is_empty() {
            self.roots.iter().filter(|r| !r.trim().is_empty()).cloned().collect()
        } else if !self.root.trim().is_empty() {
            vec![self.root.clone()]
        } else {
            Vec::new()
        }
    }

    pub fn is_ignored(&self, name: &str) -> bool {
        name.starts_with('.')
            || self.ignore.iter().any(|i| i.eq_ignore_ascii_case(name))
            || self.projects.get(name).is_some_and(|p| p.ignore)
    }

    pub fn editor_label(&self) -> String {
        let cmd = self.editor.trim().to_lowercase();
        match cmd.as_str() {
            "" | "code" | "code.cmd" => "VS Code".to_string(),
            "code-insiders" => "VS Code Insiders".to_string(),
            "cursor" => "Cursor".to_string(),
            "windsurf" => "Windsurf".to_string(),
            "zed" => "Zed".to_string(),
            "nvim" => "Neovim".to_string(),
            other => {
                let mut ch = other.chars();
                match ch.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), ch.as_str()),
                    None => "Editor".to_string(),
                }
            }
        }
    }
}

fn dir_from_env(var: &str, app: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_else(|| ".".into())).join(app)
}

/// `%APPDATA%\repodeck\repodeck.toml` (or `REPODECK_CONFIG`).
pub fn config_path() -> PathBuf {
    if let Some(p) = std::env::var_os("REPODECK_CONFIG") {
        return PathBuf::from(p);
    }
    dir_from_env("APPDATA", "repodeck").join("repodeck.toml")
}

/// One-time migration from legacy `%APPDATA%\project-radar\radar.toml` when upgrading.
fn maybe_migrate_legacy_config() {
    if std::env::var_os("REPODECK_CONFIG").is_some() {
        return;
    }
    let new_path = config_path();
    if new_path.exists() {
        return;
    }
    let old_path = dir_from_env("APPDATA", "project-radar").join("radar.toml");
    if old_path.exists() {
        if let Some(parent) = new_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(&old_path, &new_path);
    }
}

/// `%LOCALAPPDATA%\repodeck\` — cached snapshot and panel state.
pub fn state_dir() -> PathBuf {
    let d = dir_from_env("LOCALAPPDATA", "repodeck");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn snapshot_path() -> PathBuf {
    state_dir().join("snapshot.json")
}

pub fn panel_closed_path() -> PathBuf {
    state_dir().join("panel_closed_ms")
}

/// Updates or inserts a key inside `[projects."<name>"]` in `repodeck.toml` while preserving comments.
/// Passing `value = None` removes the key (or creates an empty section if `key` is empty).
pub fn upsert_project_field(name: &str, key: &str, value: Option<&str>) -> Result<(), String> {
    maybe_migrate_legacy_config();
    let path = config_path();
    let content = if path.exists() {
        std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        format!("root = \"{}\"\n", Config::default().root.replace('\\', "/"))
    };
    let updated = apply_project_field(&content, name, key, value);
    let _: Config = toml::from_str(&updated).map_err(|e| format!("Invalid TOML after edit: {e}"))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, updated).map_err(|e| format!("{}: {e}", path.display()))
}

/// Registers a project in `repodeck.toml` so it is no longer counted as unlisted.
pub fn ensure_project_listed(name: &str) -> Result<(), String> {
    upsert_project_field(name, "", None)
}

/// Sets the primary `root` folder in `repodeck.toml` (creating the starter file if missing).
pub fn set_root(dir: &str) -> Result<(), String> {
    maybe_migrate_legacy_config();
    let clean = dir.trim().replace('\\', "/");
    if clean.is_empty() {
        return Err("Folder path cannot be empty".to_string());
    }
    let path = config_path();
    if !path.exists() {
        crate::init::create(&clean).map(|_| ())?;
        return Ok(());
    }
    let content = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let updated = apply_root_field(&content, &clean);
    let _: Config = toml::from_str(&updated).map_err(|e| format!("Invalid TOML after edit: {e}"))?;
    std::fs::write(&path, updated).map_err(|e| format!("{}: {e}", path.display()))
}

fn apply_root_field(content: &str, dir: &str) -> String {
    let eol = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = content.lines().map(ToString::to_string).collect();
    let new_line = format!("root = {}", quote_toml_string(dir));
    let mut replaced = false;
    let mut first_section = lines.len();
    for (i, line) in lines.iter_mut().enumerate() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            first_section = i;
            break;
        }
        if !t.starts_with('#') && t.split_once('=').is_some_and(|(k, _)| k.trim() == "root") {
            *line = new_line.clone();
            replaced = true;
            break;
        }
    }
    if !replaced {
        lines.insert(first_section.min(lines.len()), new_line);
    }
    let mut out = lines.join(eol);
    if !out.ends_with(eol) {
        out.push_str(eol);
    }
    out
}

fn escape_toml_key(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn section_matches(header: &str, name: &str) -> bool {
    let t = header.trim();
    if !(t.starts_with("[projects.") && t.ends_with(']')) {
        return false;
    }
    let inner = t["[projects.".len()..t.len() - 1].trim();
    let unquoted = inner.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(inner);
    unquoted.replace("\\\"", "\"").replace("\\\\", "\\") == name
}

fn apply_project_field(content: &str, name: &str, key: &str, value: Option<&str>) -> String {
    let eol = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = content.lines().map(ToString::to_string).collect();

    let mut sec_start: Option<usize> = None;
    let mut sec_end: usize = lines.len();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if sec_start.is_some() {
                sec_end = i;
                break;
            }
            if section_matches(t, name) {
                sec_start = Some(i);
            }
        }
    }

    let formatted_line = if key.is_empty() { None } else { value.map(|v| format!("{key} = {v}")) };

    if let Some(start) = sec_start {
        if !key.is_empty() {
            let mut replaced = false;
            let mut i = start + 1;
            while i < sec_end {
                let t = lines[i].trim();
                let is_key = !t.starts_with('#') && t.split_once('=').is_some_and(|(k, _)| k.trim() == key);
                if is_key {
                    if let Some(ref nl) = formatted_line {
                        lines[i] = nl.clone();
                    } else {
                        lines.remove(i);
                        sec_end -= 1;
                        continue;
                    }
                    replaced = true;
                    break;
                }
                i += 1;
            }
            if !replaced
                && let Some(nl) = formatted_line
            {
                let mut insert_at = sec_end;
                while insert_at > start + 1 && lines[insert_at - 1].trim().is_empty() {
                    insert_at -= 1;
                }
                lines.insert(insert_at, nl);
            }
        }
    } else {
        if !lines.is_empty() && !lines.last().unwrap().trim().is_empty() {
            lines.push(String::new());
        }
        lines.push(format!("[projects.\"{}\"]", escape_toml_key(name)));
        if let Some(nl) = formatted_line {
            lines.push(nl);
        }
    }

    let mut out = lines.join(eol);
    if !out.ends_with(eol) {
        out.push_str(eol);
    }
    out
}

pub fn quote_toml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_and_creates_project_sections() {
        let base = "root = \"D:/projects\"\n\n[projects.\"alpha\"]\n# keep comment\nnext = \"one\"\n\n[projects.\"beta\"]\nquiet = true\n";
        let r1 = apply_project_field(base, "alpha", "quiet", Some("true"));
        let c1: Config = toml::from_str(&r1).unwrap();
        assert!(c1.projects["alpha"].quiet);
        assert_eq!(c1.projects["alpha"].next.as_deref(), Some("one"));
        assert!(r1.contains("# keep comment"));

        let r2 = apply_project_field(&r1, "alpha", "next", Some("\"two\""));
        let c2: Config = toml::from_str(&r2).unwrap();
        assert_eq!(c2.projects["alpha"].next.as_deref(), Some("two"));

        let r3 = apply_project_field(&r2, "gamma", "ignore", Some("true"));
        let c3: Config = toml::from_str(&r3).unwrap();
        assert!(c3.projects["gamma"].ignore);
        assert!(c3.projects["beta"].quiet);

        let r4 = apply_project_field(&r3, "alpha", "quiet", None);
        let c4: Config = toml::from_str(&r4).unwrap();
        assert!(!c4.projects["alpha"].quiet);
    }

    #[test]
    fn supports_multiple_roots() {
        let c: Config = toml::from_str("roots = [\"D:/work\", \"D:/oss\"]\neditor = \"cursor\"\n").unwrap();
        assert_eq!(c.all_roots(), vec!["D:/work", "D:/oss"]);
        assert_eq!(c.editor_label(), "Cursor");
    }

    #[test]
    fn updates_root_preserving_comments() {
        let base = "# RepoDeck\nroot = \"\"\nactive_days = 14\n\n[projects.\"a\"]\n";
        let updated = apply_root_field(base, "C:/Users/dev/code");
        let parsed: Config = toml::from_str(&updated).unwrap();
        assert_eq!(parsed.root, "C:/Users/dev/code");
        assert!(updated.contains("# RepoDeck"));
        assert!(updated.contains("active_days = 14"));

        let empty: Config = toml::from_str("root = \"\"\n").unwrap();
        assert!(empty.all_roots().is_empty());
    }
}
