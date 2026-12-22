//! Snapshot data structures produced by the scanner and consumed by the CLI, tray, and panel.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    /// Recent activity.
    Active,
    /// Idle for a while.
    Stalled,
    /// Inactive for a long time.
    Dormant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Alert {
    /// Many uncommitted changes in git.
    Dirty(u32),
    /// Git repository without any configured remote.
    NoRemote,
    /// Local commits not pushed to the remote yet.
    Unpushed(u32),
    /// Active/stalled folder not using git.
    NoGit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityKind {
    /// Latest change was a git commit.
    Commit,
    /// Modified or untracked files are newer than the latest commit.
    Edit,
    /// Non-git folder (or repo without commits): filesystem modification timestamp.
    Folder,
    #[default]
    Unknown,
}

impl ActivityKind {
    pub fn label(self) -> &'static str {
        match self {
            ActivityKind::Commit => "last commit",
            ActivityKind::Edit => "uncommitted edit",
            ActivityKind::Folder => "folder timestamp",
            ActivityKind::Unknown => "unknown date",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommitInfo {
    pub timestamp: i64,
    pub subject: String,
}

impl Alert {
    /// Whether this alert represents backup/data-loss risk rather than local workspace hygiene.
    pub fn is_backup(&self) -> bool {
        !matches!(self, Alert::Dirty(_))
    }

    pub fn text(&self) -> String {
        match self {
            Alert::Dirty(n) => format!("{n} uncommitted"),
            Alert::NoRemote => "no git remote".to_string(),
            Alert::Unpushed(1) => "1 unpushed commit".to_string(),
            Alert::Unpushed(n) => format!("{n} unpushed commits"),
            Alert::NoGit => "no git".to_string(),
        }
    }

    /// Plain-English explanation of why the alert fired and what to do next.
    pub fn detail(&self) -> String {
        match self {
            Alert::Dirty(n) => format!(
                "{n} local files have uncommitted changes. Review, commit, or discard temporary edits."
            ),
            Alert::NoRemote => {
                "This repo only exists on this disk. Add a remote (e.g. GitHub) for off-site backup.".to_string()
            }
            Alert::Unpushed(1) => {
                "You have 1 local commit not pushed yet. Run `git push` to back it up.".to_string()
            }
            Alert::Unpushed(n) => {
                format!("You have {n} local commits not pushed yet. Run `git push` to back them up.")
            }
            Alert::NoGit => {
                "This folder is not tracked by git. Initialize it with `git init` if you want version history.".to_string()
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub path: String,
    pub is_git: bool,
    /// Unix timestamp (seconds) of the latest detected activity. 0 = unknown.
    pub last_activity: i64,
    pub age_days: i64,
    pub class: Class,
    pub alerts: Vec<Alert>,
    pub next: Option<String>,
    /// Listed in `repodeck.toml`. Unlisted folders are flagged for triage.
    pub listed: bool,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    /// Commit count per week across the last 12 weeks (index 0 = oldest, 11 = last 7 days).
    #[serde(default)]
    pub weekly: Vec<u16>,
    /// Completed / total checkboxes parsed from `NEXT.md`.
    #[serde(default)]
    pub progress: Option<(u32, u32)>,
    #[serde(default)]
    pub dirty_modified: u32,
    #[serde(default)]
    pub dirty_untracked: u32,
    /// Sample of up to 12 uncommitted paths.
    #[serde(default)]
    pub dirty_sample: Vec<String>,
    #[serde(default)]
    pub ahead: u32,
    #[serde(default)]
    pub behind: u32,
    #[serde(default)]
    pub quiet: bool,
    #[serde(default)]
    pub remote_url: Option<String>,
    #[serde(default)]
    pub activity_kind: ActivityKind,
    /// Up to 5 most recent commits (newest first).
    #[serde(default)]
    pub recent_commits: Vec<CommitInfo>,
}

pub const WEEKS: usize = 12;

/// Short relative age: `today`, `1 d`, `19 d`, `3 mo`, `2 yr`.
pub fn age_text(days: i64) -> String {
    match days {
        0 => "today".into(),
        1 => "1 d".into(),
        d if d < 60 => format!("{d} d"),
        d if d < 700 => format!("{} mo", d / 30),
        d if d < 4000 => format!("{} yr", d / 365),
        _ => "—".into(),
    }
}

/// Readable relative age: `today`, `yesterday`, `19 days ago`, `3 months ago`, `2 years ago`.
pub fn age_text_long(days: i64) -> String {
    match days {
        0 => "today".into(),
        1 => "yesterday".into(),
        d if d < 60 => format!("{d} days ago"),
        d if d < 700 => {
            let m = d / 30;
            if m == 1 { "1 month ago".into() } else { format!("{m} months ago") }
        }
        d if d < 4000 => {
            let y = d / 365;
            if y == 1 { "1 year ago".into() } else { format!("{y} years ago") }
        }
        _ => "no timestamp".into(),
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub generated_at: i64,
    pub root: String,
    pub projects: Vec<Project>,
}

impl Snapshot {
    pub fn of_class(&self, class: Class) -> impl Iterator<Item = &Project> {
        self.projects.iter().filter(move |p| p.class == class)
    }

    /// Total commits per week across all projects.
    pub fn weekly_total(&self) -> Vec<u32> {
        let mut t = vec![0u32; WEEKS];
        for p in &self.projects {
            for (i, v) in p.weekly.iter().enumerate().take(WEEKS) {
                t[i] += *v as u32;
            }
        }
        t
    }

    pub fn unlisted(&self) -> usize {
        self.projects.iter().filter(|p| !p.listed).count()
    }

    /// Actionable alerts: active or stalled projects with at least one alert.
    pub fn alert_count(&self) -> usize {
        self.projects
            .iter()
            .filter(|p| p.class != Class::Dormant && !p.alerts.is_empty())
            .count()
    }

    /// Dormant projects that still have backup risks (no remote or unpushed commits).
    pub fn backup_risk(&self) -> impl Iterator<Item = &Project> {
        self.of_class(Class::Dormant)
            .filter(|p| p.alerts.iter().any(Alert::is_backup))
    }
}
