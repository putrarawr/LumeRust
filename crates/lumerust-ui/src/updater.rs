use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/putrarawr/LumeRust/releases/latest";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    AppImage,
    DebSystem,
    RpmSystem,
    LocalTarball,
}

impl InstallKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::AppImage => "AppImage",
            Self::DebSystem => "Debian (.deb)",
            Self::RpmSystem => "RPM (.rpm)",
            Self::LocalTarball => "Local (~/.local/bin)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseAsset {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub install_kind: InstallKind,
    pub asset: Option<ReleaseAsset>,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateCheckResult {
    UpToDate { latest: String },
    Available(UpdateInfo),
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

pub fn detect_install_kind() -> InstallKind {
    if std::env::var_os("APPIMAGE").is_some() {
        return InstallKind::AppImage;
    }

    let in_usr = std::env::current_exe()
        .ok()
        .is_some_and(|p| p.starts_with("/usr/bin") || p.starts_with("/usr/local/bin"));

    if in_usr {
        if command_exists("dpkg") && command_exists("apt-get") {
            return InstallKind::DebSystem;
        }
        if command_exists("rpm") && (command_exists("dnf") || command_exists("zypper")) {
            return InstallKind::RpmSystem;
        }
    }

    InstallKind::LocalTarball
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v').trim_start_matches('V');
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

fn select_asset(assets: &[GhAsset], kind: InstallKind) -> Option<ReleaseAsset> {
    let predicate: fn(&str) -> bool = match kind {
        InstallKind::AppImage => |n| n.ends_with(".AppImage"),
        InstallKind::DebSystem => |n| n.ends_with(".deb"),
        InstallKind::RpmSystem => |n| n.ends_with(".rpm"),
        InstallKind::LocalTarball => |n| n.ends_with(".tar.gz"),
    };

    assets
        .iter()
        .find(|a| predicate(&a.name))
        .map(|a| ReleaseAsset {
            name: a.name.clone(),
            download_url: a.browser_download_url.clone(),
            size_bytes: a.size,
        })
}

pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    tokio::task::spawn_blocking(check_for_updates_blocking)
        .await
        .map_err(|e| format!("Update check task failed: {e}"))?
}

fn check_for_updates_blocking() -> Result<UpdateCheckResult, String> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: LumeRust-Updater",
            LATEST_RELEASE_API,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("404") {
            return Ok(UpdateCheckResult::UpToDate {
                latest: CURRENT_VERSION.to_string(),
            });
        }
        return Err("Could not reach GitHub Releases".to_string());
    }

    let release: GhRelease = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;

    let latest_clean = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(UpdateCheckResult::UpToDate {
            latest: latest_clean,
        });
    }

    let install_kind = detect_install_kind();
    let asset = select_asset(&release.assets, install_kind);
    let checksums_url = release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS.txt")
        .map(|a| a.browser_download_url.clone());

    Ok(UpdateCheckResult::Available(UpdateInfo {
        version: latest_clean,
        tag_name: release.tag_name,
        html_url: release.html_url,
        install_kind,
        asset,
        checksums_url,
    }))
}

pub async fn download_and_install_update(info: UpdateInfo) -> Result<String, String> {
    tokio::task::spawn_blocking(move || install_update_blocking(&info))
        .await
        .map_err(|e| format!("Update task failed: {e}"))?
}

fn install_update_blocking(info: &UpdateInfo) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;

    let asset = info
        .asset
        .as_ref()
        .ok_or_else(|| {
            format!(
                "No {} package found in release {}",
                info.install_kind.label(),
                info.tag_name
            )
        })?;

    // Use a private per-user directory (never predictable world-writable /tmp)
    let base_dir = dirs::runtime_dir()
        .or_else(dirs::cache_dir)
        .ok_or_else(|| "Could not locate private user runtime/cache directory".to_string())?;
    let work_dir = base_dir.join(format!("lumerust-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work_dir);
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Failed to create private update dir: {e}"))?;
    let _ = std::fs::set_permissions(&work_dir, std::fs::Permissions::from_mode(0o700));

    let downloaded = work_dir.join(&asset.name);
    download_file(&asset.download_url, &downloaded)?;

    // Fail-closed SHA-256 verification whenever SHA256SUMS.txt is published with the release
    if let Some(ref sums_url) = info.checksums_url {
        let sums_path = work_dir.join("SHA256SUMS.txt");
        download_file(sums_url, &sums_path)
            .map_err(|e| format!("Failed to download SHA256SUMS.txt for verification: {e}"))?;
        let sums_body = std::fs::read_to_string(&sums_path)
            .map_err(|e| format!("Failed to read SHA256SUMS.txt: {e}"))?;
        let expected_hash = find_expected_sha256(&sums_body, &asset.name).ok_or_else(|| {
            let _ = std::fs::remove_file(&downloaded);
            format!(
                "Asset '{}' missing from SHA256SUMS.txt; update aborted",
                asset.name
            )
        })?;
        let actual_hash = compute_sha256(&downloaded)?;
        if !actual_hash.eq_ignore_ascii_case(&expected_hash) {
            let _ = std::fs::remove_file(&downloaded);
            return Err("SHA-256 checksum mismatch; update aborted".to_string());
        }
    }

    match info.install_kind {
        InstallKind::AppImage => {
            let appimage_path = std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .ok_or_else(|| "APPIMAGE environment variable not set".to_string())?;
            let staged = appimage_path.with_extension("AppImage.new");
            std::fs::copy(&downloaded, &staged)
                .map_err(|e| format!("Failed to stage AppImage: {e}"))?;
            let _ = Command::new("chmod").arg("+x").arg(&staged).status();
            std::fs::rename(&staged, &appimage_path)
                .map_err(|e| format!("Failed to replace AppImage: {e}"))?;
            Ok(format!(
                "Updated AppImage to v{}. Click Restart to launch the new version",
                info.version
            ))
        }
        InstallKind::DebSystem => {
            let status = Command::new("pkexec")
                .args(["apt-get", "install", "-y", "--allow-downgrades"])
                .arg(&downloaded)
                .status()
                .map_err(|e| format!("Failed to run pkexec apt-get: {e}"))?;
            if !status.success() {
                return Err("Package installation was cancelled or failed".to_string());
            }
            Ok(format!(
                "Installed v{} (.deb). Click Restart to launch the new version",
                info.version
            ))
        }
        InstallKind::RpmSystem => {
            let mgr = if command_exists("dnf") { "dnf" } else { "zypper" };
            let status = Command::new("pkexec")
                .args([mgr, "install", "-y"])
                .arg(&downloaded)
                .status()
                .map_err(|e| format!("Failed to run pkexec {mgr}: {e}"))?;
            if !status.success() {
                return Err("RPM installation was cancelled or failed".to_string());
            }
            Ok(format!(
                "Installed v{} (.rpm). Click Restart to launch the new version",
                info.version
            ))
        }
        InstallKind::LocalTarball => {
            let extract_dir = work_dir.join("extracted");
            std::fs::create_dir_all(&extract_dir)
                .map_err(|e| format!("Failed to create extract dir: {e}"))?;
            let tar_ok = Command::new("tar")
                .args(["-xzf"])
                .arg(&downloaded)
                .args(["-C"])
                .arg(&extract_dir)
                .status()
                .is_ok_and(|s| s.success());
            if !tar_ok {
                return Err("Failed to extract release archive".to_string());
            }

            let install_script = std::fs::read_dir(&extract_dir)
                .ok()
                .and_then(|mut entries| {
                    entries.find_map(|e| {
                        let candidate = e.ok()?.path().join("install.sh");
                        candidate.exists().then_some(candidate)
                    })
                })
                .ok_or_else(|| "Release archive missing install.sh".to_string())?;

            let status = Command::new("bash")
                .arg(&install_script)
                .status()
                .map_err(|e| format!("Failed to run update installer: {e}"))?;
            if !status.success() {
                return Err("Local update install script failed".to_string());
            }

            Ok(format!(
                "Installed v{} into ~/.local/bin. Click Restart to launch the new version",
                info.version
            ))
        }
    }
}

pub fn open_url_in_browser(url: &str) {
    let _ = Command::new("xdg-open").arg(url).spawn();
}

pub fn relaunch_application() {
    let target = if let Some(appimage) = std::env::var_os("APPIMAGE") {
        PathBuf::from(appimage)
    } else if let Some(local_bin) = dirs::home_dir().map(|h| h.join(".local/bin/lumerust-ui"))
        && local_bin.exists()
        && detect_install_kind() == InstallKind::LocalTarball
    {
        local_bin
    } else if let Ok(exe) = std::env::current_exe() {
        exe
    } else {
        PathBuf::from("lumerust-ui")
    };

    let _ = Command::new(target).spawn();
    std::process::exit(0);
}

pub fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn download_file(url: &str, dest: &Path) -> Result<(), String> {
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "180",
            "-H",
            "User-Agent: LumeRust-Updater",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .status()
        .map_err(|e| format!("Failed to start curl download: {e}"))?;

    if !status.success() {
        return Err(format!("Download failed for {url}"));
    }
    Ok(())
}

fn find_expected_sha256(sums_body: &str, filename: &str) -> Option<String> {
    for line in sums_body.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == filename {
            return Some(hash.to_string());
        }
    }
    None
}

fn compute_sha256(path: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| format!("Failed to run sha256sum: {e}"))?;
    if !out.status.success() {
        return Err("sha256sum returned non-zero status".to_string());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .split_whitespace()
        .next()
        .map(|s| s.to_string())
        .ok_or_else(|| "Unexpected sha256sum output".to_string())
}

fn command_exists(name: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {name} >/dev/null 2>&1")])
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags_correctly() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.9.9", "v1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
    }

    #[test]
    fn parses_sha256sums_lines() {
        let body = "abc123def456  lumerust_0.2.0_amd64.deb\n999888777666  LumeRust-0.2.0-x86_64.AppImage\n";
        assert_eq!(
            find_expected_sha256(body, "LumeRust-0.2.0-x86_64.AppImage").as_deref(),
            Some("999888777666")
        );
        assert_eq!(find_expected_sha256(body, "missing.rpm"), None);
    }

    #[test]
    fn selects_matching_asset_for_install_kind() {
        let assets = vec![
            GhAsset {
                name: "lumerust_0.2.0_amd64.deb".into(),
                browser_download_url: "https://example.com/deb".into(),
                size: 100,
            },
            GhAsset {
                name: "LumeRust-0.2.0-x86_64.AppImage".into(),
                browser_download_url: "https://example.com/appimage".into(),
                size: 200,
            },
            GhAsset {
                name: "lumerust-0.2.0-x86_64-linux.tar.gz".into(),
                browser_download_url: "https://example.com/tar".into(),
                size: 150,
            },
        ];
        assert_eq!(
            select_asset(&assets, InstallKind::AppImage).unwrap().name,
            "LumeRust-0.2.0-x86_64.AppImage"
        );
        assert_eq!(
            select_asset(&assets, InstallKind::DebSystem).unwrap().name,
            "lumerust_0.2.0_amd64.deb"
        );
        assert_eq!(
            select_asset(&assets, InstallKind::LocalTarball).unwrap().name,
            "lumerust-0.2.0-x86_64-linux.tar.gz"
        );
    }
}
