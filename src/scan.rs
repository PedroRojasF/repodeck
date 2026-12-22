//! Parallel workspace scanner: inspects git status, commits, remotes, and `NEXT.md` across roots.

use crate::config::Config;
use crate::model::{ActivityKind, Alert, Class, CommitInfo, Project, Snapshot, WEEKS};
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_STAT: usize = 200;

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn scan(cfg: &Config) -> Snapshot {
    let roots = cfg.all_roots();
    let multi_root = roots.len() > 1;
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    for root_str in &roots {
        let root = PathBuf::from(root_str);
        let root_tag = root.file_name().and_then(|s| s.to_str()).unwrap_or(root_str);
        for e in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let Ok(raw_name) = e.file_name().into_string() else { continue };
            if cfg.is_ignored(&raw_name) {
                continue;
            }
            let name = if multi_root && seen_names.contains(&raw_name.to_lowercase()) {
                format!("{raw_name} ({root_tag})")
            } else {
                seen_names.insert(raw_name.to_lowercase());
                raw_name
            };
            dirs.push((name, e.path()));
        }
    }
    dirs.sort_by_key(|a| a.0.to_lowercase());

    let now = now_unix();
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Project>> = Mutex::new(Vec::with_capacity(dirs.len()));
    let workers = 8.min(dirs.len().max(1));

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((name, path)) = dirs.get(i) else { break };
                    let p = inspect(cfg, name, path, now);
                    out.lock().unwrap().push(p);
                }
            });
        }
    });

    let mut projects = out.into_inner().unwrap();
    projects.sort_by(|a, b| b.last_activity.cmp(&a.last_activity).then(a.name.cmp(&b.name)));
    Snapshot { generated_at: now, root: roots.join(", "), projects }
}

fn inspect(cfg: &Config, name: &str, path: &Path, now: i64) -> Project {
    let is_git = path.join(".git").exists();
    let mut dirty = 0u32;
    let mut dirty_modified = 0u32;
    let mut dirty_untracked = 0u32;
    let mut dirty_sample = Vec::new();
    let mut ahead = 0u32;
    let mut behind = 0u32;
    let mut has_remote = false;
    let mut remote_url = None;
    let mut newest_dirty = 0i64;
    let mut last_commit = 0i64;
    let mut branch = None;
    let mut subject = None;
    let mut recent_commits = Vec::new();
    let mut weekly = Vec::new();

    if is_git {
        if let Some(out) = git(path, &["status", "--porcelain=v1", "-b"]) {
            for (i, line) in out.lines().enumerate() {
                if i == 0 && line.starts_with("##") {
                    ahead = parse_bracket_num(line, "ahead ");
                    behind = parse_bracket_num(line, "behind ");
                    branch = parse_branch(line);
                    continue;
                }
                dirty += 1;
                let rel = status_path(line);
                if line.starts_with("??") {
                    dirty_untracked += 1;
                    if dirty_sample.len() < 12 {
                        dirty_sample.push(format!("{rel} (new)"));
                    }
                } else {
                    dirty_modified += 1;
                    if dirty_sample.len() < 12 {
                        dirty_sample.push(format!("{rel} (mod)"));
                    }
                }
                if (dirty as usize) <= MAX_STAT
                    && let Some(m) = mtime(&path.join(&rel))
                {
                    newest_dirty = newest_dirty.max(m);
                }
            }
        }
        if let Some(out) = git(path, &["log", "-5", "--format=%ct%x09%s"]) {
            for line in out.lines() {
                let (ct, subj) = line.trim_end().split_once('\t').unwrap_or((line.trim(), ""));
                if let Ok(t) = ct.trim().parse::<i64>() {
                    if last_commit == 0 {
                        last_commit = t;
                        if !subj.is_empty() {
                            subject = Some(subj.to_string());
                        }
                    }
                    recent_commits.push(CommitInfo { timestamp: t, subject: subj.to_string() });
                }
            }
        }
        weekly = weekly_commits(path, now);
        if let Some(rem) = git(path, &["remote"]) {
            let first = rem.lines().map(str::trim).find(|s| !s.is_empty());
            if let Some(rname) = first {
                has_remote = true;
                remote_url = git(path, &["remote", "get-url", rname])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }
        }
    }

    let (mut last, mut activity_kind) = if newest_dirty > last_commit {
        (newest_dirty, ActivityKind::Edit)
    } else if last_commit > 0 {
        (last_commit, ActivityKind::Commit)
    } else {
        (0, ActivityKind::Unknown)
    };
    if last == 0 {
        last = newest_mtime(path);
        activity_kind = if last > 0 { ActivityKind::Folder } else { ActivityKind::Unknown };
    }

    let age_days = if last > 0 { ((now - last) / 86_400).max(0) } else { i64::MAX / 2 };
    let class = if age_days <= cfg.active_days {
        Class::Active
    } else if age_days <= cfg.dormant_days {
        Class::Stalled
    } else {
        Class::Dormant
    };

    let mut alerts = Vec::new();
    if class != Class::Dormant && dirty >= cfg.dirty_threshold {
        alerts.push(Alert::Dirty(dirty));
    }
    if age_days <= cfg.no_remote_days {
        if is_git && !has_remote {
            alerts.push(Alert::NoRemote);
        } else if is_git && ahead > 0 {
            alerts.push(Alert::Unpushed(ahead));
        }
    }
    if !is_git && age_days <= cfg.dormant_days {
        alerts.push(Alert::NoGit);
    }

    let quiet = cfg.projects.get(name).is_some_and(|p| p.quiet);
    if quiet {
        alerts.clear();
    }

    let (file_next, progress) = read_next(path);
    let next = file_next.or_else(|| cfg.projects.get(name).and_then(|p| p.next.clone()));

    Project {
        name: name.to_string(),
        path: path.to_string_lossy().into_owned(),
        is_git,
        last_activity: last,
        age_days,
        class,
        alerts,
        next,
        listed: cfg.projects.contains_key(name),
        branch,
        subject,
        weekly,
        progress,
        dirty_modified,
        dirty_untracked,
        dirty_sample,
        ahead,
        behind,
        quiet,
        remote_url,
        activity_kind,
        recent_commits,
    }
}

/// Commit counts across the last 12 seven-day buckets (index 11 = most recent 7 days).
fn weekly_commits(path: &Path, now: i64) -> Vec<u16> {
    let mut buckets = vec![0u16; WEEKS];
    let since = format!("--since={}.days", WEEKS * 7);
    if let Some(out) = git(path, &["log", "--branches", &since, "--format=%ct"]) {
        for line in out.lines() {
            if let Ok(ct) = line.trim().parse::<i64>() {
                let idx = ((now - ct).max(0) / (7 * 86_400)) as usize;
                if idx < WEEKS {
                    let b = &mut buckets[WEEKS - 1 - idx];
                    *b = b.saturating_add(1);
                }
            }
        }
    }
    buckets
}

fn parse_branch(line: &str) -> Option<String> {
    let l = line.trim_start_matches('#').trim();
    let l = l.strip_prefix("No commits yet on ").unwrap_or(l);
    let b = l.split("...").next()?.split(' ').next()?;
    (!b.is_empty()).then(|| b.to_string())
}

fn git(path: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_bracket_num(line: &str, key: &str) -> u32 {
    let Some((_, bracket)) = line.split_once('[') else { return 0 };
    let bracket = bracket.split(']').next().unwrap_or(bracket);
    bracket
        .split_once(key)
        .map(|(_, rest)| rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>())
        .and_then(|d| d.parse().ok())
        .unwrap_or(0)
}

fn status_path(line: &str) -> String {
    let rest = line.get(3..).unwrap_or("");
    let rest = rest.rsplit(" -> ").next().unwrap_or(rest);
    rest.trim().trim_matches('"').to_string()
}

fn mtime(p: &Path) -> Option<i64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)
}

fn newest_mtime(dir: &Path) -> i64 {
    let mut best = mtime(dir).unwrap_or(0);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if let Some(m) = e.metadata().ok().and_then(|m| m.modified().ok())
            && let Ok(d) = m.duration_since(UNIX_EPOCH)
        {
            best = best.max(d.as_secs() as i64);
        }
    }
    best
}

fn read_next(dir: &Path) -> (Option<String>, Option<(u32, u32)>) {
    let Ok(text) = std::fs::read_to_string(dir.join("NEXT.md")) else { return (None, None) };
    let (mut done, mut total) = (0u32, 0u32);
    let mut first_open: Option<String> = None;
    let mut first_line: Option<String> = None;
    for line in text.lines() {
        let t = line.trim();
        let item = t.trim_start_matches(['-', '*', '+']).trim();
        if let Some(rest) = item.strip_prefix("[ ]") {
            total += 1;
            first_open.get_or_insert_with(|| rest.trim().to_string());
        } else if item.strip_prefix("[x]").or_else(|| item.strip_prefix("[X]")).is_some() {
            total += 1;
            done += 1;
        } else if first_line.is_none() {
            let l = t.trim_start_matches(['#', '-', '*', '>']).trim();
            if !l.is_empty() {
                first_line = Some(l.to_string());
            }
        }
    }
    if total > 0 {
        (first_open.or_else(|| Some("All tasks done".to_string())), Some((done, total)))
    } else {
        (first_line, None)
    }
}
