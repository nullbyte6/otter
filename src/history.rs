//! The commands that ended, kept between runs, and what the history panel shows of them.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use otter_core::{Record, redact};
use serde::{Deserialize, Serialize};
use slint::{ModelRc, VecModel};

use crate::app::describe_duration;
use crate::{AppWindow, HistoryEntry};

/// Commands kept before the oldest ones are forgotten.
const LIMIT: usize = 5_000;

/// Commands that the panel lists at once.
const SHOWN: usize = 100;

/// A command as it is saved. `time` is when it ended, in seconds since 1970.
#[derive(Serialize, Deserialize)]
struct Entry {
    time: u64,
    folder: String,
    command: String,
    failed: bool,
    milliseconds: u64,
    output: String,
}

/// The saved commands while the panel is open, from the newest to the oldest.
#[derive(Default)]
pub struct History {
    entries: Vec<Entry>,
    shown: Vec<usize>,
    selected: usize,
}

impl History {
    /// Reads the saved commands and lists all of them.
    pub fn open(&mut self, window: &AppWindow) {
        self.entries = load();
        self.filter(window, "", false);
    }

    /// Lists the commands whose text or folder holds every word of the query and, when
    /// asked, only those that failed.
    pub fn filter(&mut self, window: &AppWindow, query: &str, failed_only: bool) {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.shown = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.failed || !failed_only)
            .filter(|(_, entry)| {
                let text: String = format!("{}\n{}", entry.command, entry.folder).to_lowercase();
                words.iter().all(|word: &String| text.contains(word))
            })
            .map(|(index, _): (usize, &Entry)| index)
            .take(SHOWN)
            .collect();
        let now: u64 = seconds_now();
        let rows: Vec<HistoryEntry> = self
            .shown
            .iter()
            .map(|index: &usize| row(&self.entries[*index], now))
            .collect();
        window.set_history_entries(ModelRc::new(VecModel::from(rows)));
        self.select(window, 0);
    }

    /// Selects a listed command, showing what it wrote.
    pub fn select(&mut self, window: &AppWindow, index: i32) {
        self.selected = usize::try_from(index)
            .unwrap_or(0)
            .min(self.shown.len().saturating_sub(1));
        window.set_history_selected(self.selected as i32);
        let output: &str = self
            .chosen()
            .map_or("", |entry: &Entry| entry.output.as_str());
        window.set_history_output(output.into());
    }

    /// The selected command.
    pub fn command(&self) -> Option<String> {
        self.chosen().map(|entry: &Entry| entry.command.clone())
    }

    /// What the selected command wrote.
    pub fn output(&self) -> Option<String> {
        self.chosen().map(|entry: &Entry| entry.output.clone())
    }

    /// The selected entry, if any is listed.
    fn chosen(&self) -> Option<&Entry> {
        self.shown
            .get(self.selected)
            .map(|index: &usize| &self.entries[*index])
    }
}

/// Saves a command that ended, without its secrets. One typed after a space is not kept.
pub fn save(record: Record) -> std::io::Result<()> {
    if record.command.starts_with(' ') || record.command.trim().is_empty() {
        return Ok(());
    }
    let Some(path) = history_file() else {
        return Ok(());
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let entry: Entry = Entry {
        time: seconds_now(),
        folder: record.folder,
        command: redact(&record.command),
        failed: record.failed,
        milliseconds: record.duration.as_millis() as u64,
        output: redact(&record.output),
    };
    let mut line: Vec<u8> = serde_json::to_vec(&entry)?;
    line.push(b'\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(&line)
}

/// Reads the saved commands from the newest, trimming the file when it holds too many.
fn load() -> Vec<Entry> {
    let Some(path) = history_file() else {
        return Vec::new();
    };
    let content: String = fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<&str> = content.lines().collect();
    let kept: &[&str] = &lines[lines.len().saturating_sub(LIMIT)..];
    if kept.len() < lines.len()
        && let Err(error) = fs::write(&path, format!("{}\n", kept.join("\n")))
    {
        eprintln!("Otter could not trim the history: {error}");
    }
    kept.iter()
        .rev()
        .filter_map(|line: &&str| serde_json::from_str::<Entry>(line).ok())
        .map(|entry: Entry| Entry {
            command: redact(&entry.command),
            output: redact(&entry.output),
            ..entry
        })
        .collect()
}

/// How the panel lists a command.
fn row(entry: &Entry, now: u64) -> HistoryEntry {
    let age: String = describe_age(now.saturating_sub(entry.time));
    let duration: String = describe_duration(Duration::from_millis(entry.milliseconds));
    HistoryEntry {
        command: entry.command.replace('\n', " ⏎ ").into(),
        detail: format!("{} · {age} · {duration}", entry.folder).into(),
        failed: entry.failed,
    }
}

/// How long ago something happened.
fn describe_age(seconds: u64) -> String {
    match seconds {
        0..60 => "now".to_string(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86400 => format!("{} h ago", seconds / 3600),
        _ => format!("{} d ago", seconds / 86400),
    }
}

/// Seconds since 1970.
fn seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since: Duration| since.as_secs())
}

/// Where the history is kept.
fn history_file() -> Option<PathBuf> {
    dirs::home_dir().map(|home: PathBuf| home.join(".otter").join("history.jsonl"))
}
