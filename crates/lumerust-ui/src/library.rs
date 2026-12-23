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

/// Builds display metadata for a user-imported `WallpaperSource` stored in `config.library`.
pub fn item_from_source(source: &WallpaperSource) -> Option<LibraryItem> {
    match source {
        WallpaperSource::Video { path }
        | WallpaperSource::Image { path }
        | WallpaperSource::Gif { path }
        | WallpaperSource::CustomShader { path } => {
            if !path.exists() {
                return None;
            }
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
            let size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            Some(LibraryItem {
                name,
                ext,
                size_label: format_size(size_bytes),
                source: source.clone(),
            })
        }
        WallpaperSource::BuiltinShader { shader } => Some(LibraryItem {
            name: shader.display_name().to_string(),
            ext: "WGSL".to_string(),
            size_label: "Built-in".to_string(),
            source: source.clone(),
        }),
    }
}

/// Scans a user-chosen folder explicitly when the user clicks "Import folder".
pub fn scan_folder_once(root: &Path) -> Vec<WallpaperSource> {
    let mut sources = Vec::new();
    scan_dir_recursive(root, 0, 2, &mut sources);
    sources.truncate(80);
    sources
}

fn scan_dir_recursive(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    out: &mut Vec<WallpaperSource>,
) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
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
            out.push(source);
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

/// Opens a native Linux multi-file picker (`zenity` on GNOME/GTK or `kdialog` on KDE).
pub async fn pick_wallpaper_files() -> Vec<PathBuf> {
    tokio::task::spawn_blocking(|| {
        if let Ok(out) = Command::new("zenity")
            .args([
                "--file-selection",
                "--multiple",
                "--separator=\n",
                "--title=Import Wallpapers (Video / GIF / Image / WGSL)",
                "--file-filter=Wallpapers | *.mp4 *.webm *.mkv *.mov *.gif *.png *.jpg *.jpeg *.webp *.wgsl *.glsl",
                "--file-filter=All Files | *",
            ])
            .output()
            && out.status.success()
        {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
        }

        if let Ok(out) = Command::new("kdialog")
            .args([
                "--getopenfilename",
                "--multiple",
                "--separate-output",
                ".",
                "*.mp4 *.webm *.mkv *.gif *.png *.jpg *.jpeg *.webp *.wgsl",
            ])
            .output()
            && out.status.success()
        {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
        }

        Vec::new()
    })
    .await
    .unwrap_or_default()
}

/// Opens a native Linux directory picker to explicitly import wallpapers from a folder.
pub async fn pick_library_folder() -> Option<PathBuf> {
    tokio::task::spawn_blocking(|| {
        if let Ok(out) = Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                "--title=Import Wallpapers from Folder",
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

/// Launches `lumerustd`, preferring a sibling binary next to `lumerust-ui` before `$PATH`,
/// and reaps the child handle in a background thread so it never turns into a `<defunct>` zombie.
pub fn spawn_daemon_process() -> Result<(), String> {
    let mut cmd = if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
        && dir.join("lumerustd").exists()
    {
        Command::new(dir.join("lumerustd"))
    } else {
        Command::new("lumerustd")
    };

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start lumerustd: {e}"))?;

    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
