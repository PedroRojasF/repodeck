//! Mission control actions: launch tools, run git commands, and edit `NEXT.md`.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskItem {
    pub line_index: usize,
    pub done: bool,
    pub text: String,
}

pub fn open_folder(path: &str) -> Result<(), String> {
    Command::new("explorer")
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open File Explorer: {e}"))
}

pub fn open_terminal(path: &str, terminal: &str) -> Result<(), String> {
    let term = terminal.trim();
    match term.to_lowercase().as_str() {
        "wt" | "wt.exe" => Command::new("wt")
            .args(["-d", path])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open Windows Terminal: {e}")),
        "cmd" | "cmd.exe" => Command::new("cmd")
            .args(["/K", "cd", "/d", path])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open cmd: {e}")),
        "pwsh" | "pwsh.exe" => {
            let esc = path.replace('\'', "''");
            Command::new("pwsh")
                .args(["-NoExit", "-Command", &format!("Set-Location -LiteralPath '{esc}'")])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Could not open pwsh: {e}"))
        }
        _ => {
            let esc = path.replace('\'', "''");
            Command::new("powershell")
                .args(["-NoExit", "-Command", &format!("Set-Location -LiteralPath '{esc}'")])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Could not open PowerShell: {e}"))
        }
    }
}

pub fn open_editor(path: &str, editor: &str) -> Result<(), String> {
    let cmd = editor.trim();
    let cmd = if cmd.is_empty() { "code" } else { cmd };
    if cmd.eq_ignore_ascii_case("code") {
        let mut candidates = Vec::<PathBuf>::new();
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local).join("Programs/Microsoft VS Code/bin/code.cmd"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("Microsoft VS Code/bin/code.cmd"));
        }
        for bin in candidates {
            if bin.exists() {
                return Command::new(bin)
                    .arg(path)
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| format!("Could not launch VS Code: {e}"));
            }
        }
    }
    Command::new("cmd")
        .args(["/C", cmd, path])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not launch `{cmd}`: {e}"))
}

/// Converts a git remote URL (HTTPS or SSH) to a browsable web URL.
pub fn remote_web_url(raw: &str) -> Option<String> {
    let u = raw.trim().trim_end_matches(".git");
    if u.starts_with("https://") || u.starts_with("http://") {
        return Some(u.to_string());
    }
    if let Some(rest) = u.strip_prefix("git@") {
        let (host, path) = rest.split_once(':')?;
        return Some(format!("https://{host}/{path}"));
    }
    if let Some(rest) = u.strip_prefix("ssh://") {
        let rest = rest.split_once('@').map(|(_, r)| r).unwrap_or(rest);
        return Some(format!("https://{rest}"));
    }
    None
}

pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Invalid URL".to_string());
    }
    Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open browser: {e}"))
}

pub fn open_file(path: &Path) -> Result<(), String> {
    Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open {}: {e}", path.display()))
}

/// Opens the native Windows folder picker dialog without flashing a console window.
pub fn pick_folder() -> Result<Option<String>, String> {
    const SCRIPT: &str = "\
Add-Type -AssemblyName System.Windows.Forms; \
$d = New-Object System.Windows.Forms.FolderBrowserDialog; \
$d.Description = 'Select your projects root folder for RepoDeck'; \
$d.UseDescriptionForTitle = $true; \
$d.ShowNewFolderButton = $false; \
if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { \
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
    Write-Output $d.SelectedPath \
}";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", SCRIPT])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not open folder picker: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "Folder picker failed".to_string() } else { err });
    }
    let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if chosen.is_empty() {
        Ok(None)
    } else {
        Ok(Some(chosen.replace('\\', "/")))
    }
}

/// Runs a git subcommand without flashing a console window and returns stdout/stderr.
pub fn run_git(path: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Could not run git: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        let combined = match (stdout.is_empty(), stderr.is_empty()) {
            (false, true) => stdout,
            (true, false) => stderr,
            (false, false) => format!("{stdout}\n{stderr}"),
            (true, true) => "Done (no output).".to_string(),
        };
        Ok(combined)
    } else {
        let msg = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            "git exited with an error".to_string()
        };
        Err(msg)
    }
}

/// Reads checkbox tasks (`- [ ]` / `- [x]`) from `NEXT.md`.
pub fn load_tasks(project_path: &str) -> Vec<TaskItem> {
    let Ok(text) = std::fs::read_to_string(Path::new(project_path).join("NEXT.md")) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let t = line.trim();
        let after_bullet = t.trim_start_matches(['-', '*', '+']).trim();
        if let Some(rest) = after_bullet.strip_prefix("[ ]") {
            items.push(TaskItem { line_index: idx, done: false, text: rest.trim().to_string() });
        } else if let Some(rest) = after_bullet.strip_prefix("[x]").or_else(|| after_bullet.strip_prefix("[X]")) {
            items.push(TaskItem { line_index: idx, done: true, text: rest.trim().to_string() });
        }
    }
    items
}

/// Toggles a checkbox task in `NEXT.md`.
pub fn toggle_task(project_path: &str, line_index: usize, done: bool) -> Result<(), String> {
    let p = Path::new(project_path).join("NEXT.md");
    let text = std::fs::read_to_string(&p).map_err(|e| format!("Could not read NEXT.md: {e}"))?;
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let trailing = text.ends_with('\n');
    let mut lines: Vec<String> = text.lines().map(ToString::to_string).collect();
    let Some(line) = lines.get_mut(line_index) else {
        return Err("Task no longer exists in NEXT.md".to_string());
    };
    let updated = if done {
        line.replacen("[ ]", "[x]", 1)
    } else if line.contains("[x]") {
        line.replacen("[x]", "[ ]", 1)
    } else {
        line.replacen("[X]", "[ ]", 1)
    };
    *line = updated;
    let mut out = lines.join(eol);
    if trailing {
        out.push_str(eol);
    }
    std::fs::write(&p, out).map_err(|e| format!("Could not save NEXT.md: {e}"))
}

/// Appends `- [ ] text` to `NEXT.md` (creating the file if needed).
pub fn add_task(project_path: &str, text: &str) -> Result<(), String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Err("Enter a task description".to_string());
    }
    let p = Path::new(project_path).join("NEXT.md");
    let mut content = if p.exists() {
        std::fs::read_to_string(&p).map_err(|e| format!("Could not read NEXT.md: {e}"))?
    } else {
        "# Next steps\n\n".to_string()
    };
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(&format!("- [ ] {clean}\n"));
    std::fs::write(&p, content).map_err(|e| format!("Could not save NEXT.md: {e}"))
}
