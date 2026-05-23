use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct DiscoveryConfig {
    pub roots: Vec<PathBuf>,
    pub scan_depth: u8,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            roots: default_roots(),
            scan_depth: 2,
        }
    }
}

fn default_roots() -> Vec<PathBuf> {
    dirs::home_dir().map(|h| vec![h]).unwrap_or_default()
}

/// Returns all directories under the configured roots that contain a `.git/` dir.
/// Mirrors the discovery logic of the claudy-session VS Code extension.
pub fn discover_projects(config: &DiscoveryConfig) -> Vec<PathBuf> {
    let mut projects = Vec::new();
    for root in &config.roots {
        scan_dir(root, 0, config.scan_depth, &mut projects);
    }
    projects.sort();
    projects.dedup();
    projects
}

/// Returns a kebab-case ASCII slug from the last path component.
pub fn project_slug(path: &Path) -> String {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    slugify(&name)
}

fn slugify(s: &str) -> String {
    let raw: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    raw.split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

const SKIP_DIRS: &[&str] = &["node_modules", "vendor", "dist", "out", ".git"];

fn scan_dir(dir: &Path, depth: u8, max_depth: u8, out: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    if dir.join(".git").is_dir() {
        out.push(dir.to_path_buf());
        // Don't descend into a git repo — mirrors extension behavior.
        return;
    }
    if depth < max_depth {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if SKIP_DIRS.contains(&name_str.as_ref()) {
                continue;
            }
            scan_dir(&path, depth + 1, max_depth, out);
        }
    }
}
