use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct ClaudeSession {
    pub id: String,
    pub title: String,
    pub modified: Option<SystemTime>,
}

/// Encodes a project path to the directory name used by Claude under `~/.claude/projects/`.
/// Mirrors the logic from the claudy-session extension (replaces '/' and '.' with '-').
pub fn encode_project_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "-")
        .replace('.', "-")
}

pub fn sessions_dir_for_project(project_path: &Path) -> Option<PathBuf> {
    let encoded = encode_project_path(project_path);
    let claude_dir = claude_home_dir().ok()?;
    Some(claude_dir.join("projects").join(encoded))
}

/// Reads all sessions for a project, sorted by mtime descending.
/// Streaming: reads each JSONL file line-by-line without loading it all into memory.
pub fn read_sessions(project_path: &Path) -> Vec<ClaudeSession> {
    let Some(sessions_dir) = sessions_dir_for_project(project_path) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&sessions_dir) else {
        return Vec::new();
    };

    let mut sessions: Vec<ClaudeSession> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_stem()?.to_str()?.to_owned();
            if path.extension()?.to_str()? != "jsonl" {
                return None;
            }
            let modified = entry.metadata().ok().and_then(|m| m.modified().ok());
            let title = extract_title(&path, &stem);
            Some(ClaudeSession {
                id: stem,
                title,
                modified,
            })
        })
        .collect();

    sessions.sort_by(|a, b| b.modified.cmp(&a.modified));
    sessions
}

#[derive(Deserialize)]
struct TitleEvent {
    #[serde(rename = "type")]
    event_type: String,
    title: Option<String>,
}

fn extract_title(path: &Path, fallback_id: &str) -> String {
    let Ok(file) = File::open(path) else {
        return fallback_label(fallback_id);
    };
    let reader = BufReader::new(file);
    let mut last_title: Option<String> = None;

    for line in reader.lines() {
        let Ok(line) = line else {
            continue;
        };
        if line.is_empty() {
            continue;
        }
        // Fast-path: skip lines that can't be an ai-title event.
        if !line.contains("ai-title") {
            continue;
        }
        if let Ok(event) = serde_json::from_str::<TitleEvent>(&line) {
            if event.event_type == "ai-title" {
                if let Some(t) = event.title {
                    last_title = Some(t);
                }
            }
        }
    }

    last_title.unwrap_or_else(|| fallback_label(fallback_id))
}

fn fallback_label(id: &str) -> String {
    format!("Session {}", &id[..id.len().min(8)])
}

/// Returns `$CLAUDE_HOME` if set, otherwise `~/.claude`.
/// Mirrors the helper already present in the Claude plugin manager.
fn claude_home_dir() -> io::Result<PathBuf> {
    if let Ok(claude_home) = std::env::var("CLAUDE_HOME") {
        return Ok(PathBuf::from(claude_home));
    }
    dirs::home_dir()
        .map(|home| home.join(".claude"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "could not determine home directory"))
}
