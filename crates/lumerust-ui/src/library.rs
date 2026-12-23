use lumerust_core::{WallpaperKind, WallpaperSource};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct LibraryItem {
    pub name: String,
    pub ext: String,
    pub size_label: String,
    pub source: WallpaperSource,
}

impl LibraryItem {
    pub fn kind(&self) -> WallpaperKind {
        self.source.kind()
    }
}

pub fn default_library_dirs() -> Vec<PathBuf> {
    let mut dirs_out = Vec::new();
    if let Some(v) = dirs::video_dir()
        && v.exists()
    {
        dirs_out.push(v);
    }
    if let Some(p) = dirs::picture_dir()
        && p.exists()
    {
        dirs_out.push(p);
    }
    dirs_out
}

pub fn scan_directories(roots: &[PathBuf]) -> Vec<LibraryItem> {
    let mut items = Vec::new();
    for root in roots {
        scan_dir_recursive(root, 0, 2, &mut items);
    }
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items.truncate(120);
    items
}

fn scan_dir_recursive(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<LibraryItem>) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'))
            {
                continue;
            }
            scan_dir_recursive(&path, depth + 1, max_depth, out);
        } else if let Ok(source) = WallpaperSource::from_path(&path) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("wallpaper")
                .to_string();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_uppercase();
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(LibraryItem {
                name,
                ext,
                size_label: format_size(size_bytes),
                source,
            });
        }
    }
}

fn format_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Opens a native Linux file picker (`zenity` on GNOME/GTK or `kdialog` on KDE).
pub async fn pick_wallpaper_file() -> Option<PathBuf> {
    tokio::task::spawn_blocking(|| {
        if let Ok(out) = Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Select Wallpaper (Video / GIF / Image / WGSL)",
                "--file-filter=Wallpapers | *.mp4 *.webm *.mkv *.mov *.gif *.png *.jpg *.jpeg *.webp *.wgsl *.glsl",
                "--file-filter=All Files | *",
            ])
            .output()
            && out.status.success()
        {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }

        if let Ok(out) = Command::new("kdialog")
            .args([
                "--getopenfilename",
                ".",
                "*.mp4 *.webm *.mkv *.gif *.png *.jpg *.jpeg *.webp *.wgsl",
            ])
            .output()
            && out.status.success()
        {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }

        None
    })
    .await
    .ok()
    .flatten()
}

/// Opens a native Linux directory picker to scan a custom wallpaper library folder.
pub async fn pick_library_folder() -> Option<PathBuf> {
    tokio::task::spawn_blocking(|| {
        if let Ok(out) = Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                "--title=Select Wallpaper Library Folder",
            ])
            .output()
            && out.status.success()
        {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }

        if let Ok(out) = Command::new("kdialog")
            .args(["--getexistingdirectory", "."])
            .output()
            && out.status.success()
        {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }

        None
    })
    .await
    .ok()
    .flatten()
}

/// Launches `lumerustd`, preferring a sibling binary next to `lumerust-ui` (e.g. target/debug/lumerustd)
/// before falling back to `$PATH`.
pub fn spawn_daemon_process() -> Result<(), String> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("lumerustd");
        if sibling.exists() {
            return Command::new(sibling)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Failed to start sibling lumerustd: {e}"));
        }
    }

    Command::new("lumerustd")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to start lumerustd from PATH: {e}"))
}
