use iced::widget::image::Handle;
use image::imageops::FilterType;
use image::{ImageBuffer, Rgba, RgbaImage};
use lumerust_core::{BuiltinShader, WallpaperKind, WallpaperSource};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

pub const THUMB_W: u32 = 320;
pub const THUMB_H: u32 = 180;

pub const GNOME_EXT_UUID: &str = "lumerust-bridge@putrarawr.github.io";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GnomeBridgeStatus {
    NotGnomeWayland,
    Enabled,
    NeedsReloginOrEnable,
    Missing,
}

pub fn check_gnome_bridge_status() -> GnomeBridgeStatus {
    let session = std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let has_wayland = std::env::var("WAYLAND_DISPLAY").is_ok();

    if !(session == "wayland" || has_wayland) || !(desktop.contains("gnome") || desktop.contains("ubuntu"))
    {
        return GnomeBridgeStatus::NotGnomeWayland;
    }

    if let Ok(out) = Command::new("gnome-extensions")
        .args(["list", "--enabled"])
        .output()
        && out.status.success()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if stdout.lines().any(|l| l.trim() == GNOME_EXT_UUID) {
            return GnomeBridgeStatus::Enabled;
        }
    }

    if let Some(ext_dir) = gnome_ext_target_dir()
        && ext_dir.join("extension.js").exists()
    {
        return GnomeBridgeStatus::NeedsReloginOrEnable;
    }

    GnomeBridgeStatus::Missing
}

fn gnome_ext_target_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("gnome-shell").join("extensions").join(GNOME_EXT_UUID))
}

fn locate_repo_extension_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("gnome-extension").join(GNOME_EXT_UUID));
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().take(4) {
            candidates.push(anc.join("gnome-extension").join(GNOME_EXT_UUID));
        }
    }
    candidates.into_iter().find(|p| p.join("extension.js").exists())
}

pub fn install_gnome_bridge_extension() -> Result<String, String> {
    let src = locate_repo_extension_dir()
        .ok_or_else(|| "Extension source directory not found; run ./install.sh from the repo".to_string())?;
    let dst = gnome_ext_target_dir()
        .ok_or_else(|| "Could not determine ~/.local/share/gnome-shell/extensions path".to_string())?;

    std::fs::create_dir_all(&dst).map_err(|e| format!("Failed to create extension dir: {e}"))?;
    for file in ["extension.js", "metadata.json"] {
        let from = src.join(file);
        let to = dst.join(file);
        std::fs::copy(&from, &to)
            .map_err(|e| format!("Failed to copy {file}: {e}"))?;
    }

    let enabled = Command::new("gnome-extensions")
        .args(["enable", GNOME_EXT_UUID])
        .output()
        .is_ok_and(|o| o.status.success());

    if enabled {
        Ok("GNOME Bridge extension enabled".to_string())
    } else {
        Ok("Extension synced. Log out and back in once to activate it".to_string())
    }
}

/// Crisp 64x64 monochrome rounded-square layered-frame window icon.
pub fn app_window_icon() -> Option<iced::window::Icon> {
    let size = 64u32;
    let mut img = ImageBuffer::from_pixel(size, size, Rgba([0, 0, 0, 0]));

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            // Outer rounded square (bg #111114, border #32323A)
            let d_outer = sd_rounded_box(fx - 32.0, fy - 32.0, 28.0, 28.0, 14.0);
            if d_outer > 0.75 {
                continue;
            }
            let outer_alpha = (0.75 - d_outer).clamp(0.0, 1.0);
            let mut r = 17.0_f32;
            let mut g = 17.0_f32;
            let mut b = 20.0_f32;

            if d_outer > -1.25 {
                r = 58.0;
                g = 58.0;
                b = 66.0;
            }

            // Back frame (offset up-left, muted silver #7A7A86)
            let d_back = sd_rounded_box(fx - 26.5, fy - 27.5, 13.5, 11.0, 4.5).abs() - 1.4;
            if d_back < 0.6 {
                let a = (0.6 - d_back).clamp(0.0, 1.0);
                r = lerp(r, 122.0, a);
                g = lerp(g, 122.0, a);
                b = lerp(b, 134.0, a);
            }

            // Front frame fill cutout (#111114) so it cleanly overlaps the back frame
            let d_front_fill = sd_rounded_box(fx - 36.5, fy - 36.0, 13.5, 11.0, 4.5);
            if d_front_fill < 0.0 {
                r = 17.0;
                g = 17.0;
                b = 20.0;
            }

            // Front frame stroke (#F4F4F6)
            let d_front = d_front_fill.abs() - 1.6;
            if d_front < 0.6 {
                let a = (0.6 - d_front).clamp(0.0, 1.0);
                r = lerp(r, 244.0, a);
                g = lerp(g, 244.0, a);
                b = lerp(b, 246.0, a);
            }

            // Center dot (#F4F4F6)
            let d_dot = ((fx - 36.5).powi(2) + (fy - 36.0).powi(2)).sqrt() - 4.2;
            if d_dot < 0.6 {
                let a = (0.6 - d_dot).clamp(0.0, 1.0);
                r = lerp(r, 244.0, a);
                g = lerp(g, 244.0, a);
                b = lerp(b, 246.0, a);
            }

            img.put_pixel(
                x,
                y,
                Rgba([
                    r.clamp(0.0, 255.0) as u8,
                    g.clamp(0.0, 255.0) as u8,
                    b.clamp(0.0, 255.0) as u8,
                    (outer_alpha * 255.0) as u8,
                ]),
            );
        }
    }

    iced::window::icon::from_rgba(img.into_raw(), size, size).ok()
}

/// Software-rasterized 16:9 preview artwork matching each built-in WGSL shader.
pub fn shader_preview_handle(shader: BuiltinShader) -> Handle {
    Handle::from_rgba(THUMB_W, THUMB_H, render_shader_rgba(shader, THUMB_W, THUMB_H))
}

/// Renders a built-in shader frame on the CPU at any 16:9 resolution.
fn render_shader_rgba(shader: BuiltinShader, w: u32, h: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let t = 2.4_f32;

    for y in 0..h {
        let uv_y = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let uv_x = (x as f32 + 0.5) / w as f32;
            let (r, g, b) = match shader {
                BuiltinShader::AuroraFlow => aurora_pixel(uv_x, uv_y, t),
                BuiltinShader::DeepNebula => nebula_pixel(uv_x, uv_y),
                BuiltinShader::CyberGrid => cyber_grid_pixel(uv_x, uv_y),
            };
            let idx = ((y * w + x) * 4) as usize;
            rgba[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    rgba
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedGnomeBg {
    picture_uri: String,
    picture_uri_dark: String,
    picture_options: String,
    screensaver_uri: String,
}

fn backup_file_path() -> Option<PathBuf> {
    dirs::cache_dir().map(|c| c.join("lumerust").join("original-gnome-bg.json"))
}

fn gsettings_get(schema: &str, key: &str) -> Option<String> {
    let out = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Some(raw.trim_matches('\'').to_string())
}

fn backup_gnome_wallpaper_if_needed() {
    let Some(backup_path) = backup_file_path() else {
        return;
    };
    let Some(uri) = gsettings_get("org.gnome.desktop.background", "picture-uri") else {
        return;
    };
    let uri_dark =
        gsettings_get("org.gnome.desktop.background", "picture-uri-dark").unwrap_or_else(|| uri.clone());

    // Never overwrite backup with a LumeRust-generated still frame
    if uri.contains("/lumerust/system/") || uri_dark.contains("/lumerust/system/") {
        return;
    }

    let options =
        gsettings_get("org.gnome.desktop.background", "picture-options").unwrap_or_else(|| "zoom".to_string());
    let screensaver =
        gsettings_get("org.gnome.desktop.screensaver", "picture-uri").unwrap_or_else(|| uri.clone());

    let saved = SavedGnomeBg {
        picture_uri: uri,
        picture_uri_dark: uri_dark,
        picture_options: options,
        screensaver_uri: screensaver,
    };
    if let Some(parent) = backup_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&saved) {
        let _ = std::fs::write(backup_path, json);
    }
}

/// Restores the user's original GNOME wallpaper when LumeRust stops or backdrop sync is disabled.
pub async fn restore_gnome_wallpaper() -> Result<String, String> {
    tokio::task::spawn_blocking(restore_gnome_wallpaper_blocking)
        .await
        .map_err(|e| format!("Restore task failed: {e}"))?
}

fn restore_gnome_wallpaper_blocking() -> Result<String, String> {
    let Some(backup_path) = backup_file_path() else {
        return Ok("No backup found".to_string());
    };
    let Ok(raw) = std::fs::read_to_string(&backup_path) else {
        return Ok("Original wallpaper unchanged".to_string());
    };
    let Ok(saved) = serde_json::from_str::<SavedGnomeBg>(&raw) else {
        return Ok("Original wallpaper unchanged".to_string());
    };

    if !saved.picture_uri.is_empty() {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-uri", &saved.picture_uri])
            .status();
    }
    if !saved.picture_uri_dark.is_empty() {
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.background",
                "picture-uri-dark",
                &saved.picture_uri_dark,
            ])
            .status();
    }
    if !saved.picture_options.is_empty() {
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.background",
                "picture-options",
                &saved.picture_options,
            ])
            .status();
    }
    if !saved.screensaver_uri.is_empty() {
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.screensaver",
                "picture-uri",
                &saved.screensaver_uri,
            ])
            .status();
    }
    Ok("Restored original GNOME wallpaper".to_string())
}

/// Sets GNOME's static wallpaper (`org.gnome.desktop.background`) to a still frame of
/// the live wallpaper. Backs up the user's original wallpaper first so stopping LumeRust
/// cleanly restores it.
pub async fn sync_gnome_wallpaper(source: WallpaperSource) -> Result<String, String> {
    tokio::task::spawn_blocking(move || sync_gnome_wallpaper_blocking(&source))
        .await
        .map_err(|e| format!("Wallpaper sync task failed: {e}"))?
}

fn sync_gnome_wallpaper_blocking(source: &WallpaperSource) -> Result<String, String> {
    let has_gsettings = Command::new("gsettings")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !has_gsettings {
        return Err("gsettings not found, skipping system wallpaper sync".to_string());
    }

    backup_gnome_wallpaper_if_needed();

    let cache_dir = dirs::cache_dir()
        .ok_or("No cache dir")?
        .join("lumerust")
        .join("system");
    std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

    let still: PathBuf = match source {
        WallpaperSource::Image { path } => path.clone(),
        WallpaperSource::Gif { path } | WallpaperSource::Video { path } => {
            let out = cache_dir.join(format!("still-{:016x}.jpg", hash_file_identity(path)));
            if !out.exists() {
                let ok = run_ffmpeg_still(path, &out, "00:00:01")
                    || run_ffmpeg_still(path, &out, "00:00:00");
                if !ok {
                    return Err("Could not extract a still frame with ffmpeg".to_string());
                }
            }
            out
        }
        WallpaperSource::BuiltinShader { shader } => {
            let out = cache_dir.join(format!("shader-{}.png", shader.slug()));
            if !out.exists() {
                let (w, h) = (1920u32, 1080u32);
                let rgba = render_shader_rgba(*shader, w, h);
                let img: RgbaImage = ImageBuffer::from_raw(w, h, rgba)
                    .ok_or("Shader still buffer size mismatch")?;
                img.save(&out).map_err(|e| e.to_string())?;
            }
            out
        }
        WallpaperSource::CustomShader { .. } => {
            return Err("Custom shaders can't be synced to the GNOME wallpaper".to_string());
        }
    };

    let uri = format!("file://{}", still.display());
    for key in ["picture-uri", "picture-uri-dark"] {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", key, &uri])
            .status();
    }
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.background", "picture-options", "zoom"])
        .status();
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.desktop.screensaver", "picture-uri", &uri])
        .status();

    Ok("GNOME wallpaper matched to live wallpaper".to_string())
}

fn run_ffmpeg_still(input: &Path, output: &Path, seek: &str) -> bool {
    Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-ss", seek, "-i"])
        .arg(input)
        .args(["-frames:v", "1", "-q:v", "2"])
        .arg(output)
        .status()
        .is_ok_and(|s| s.success())
        && output.exists()
}

/// Sleek dark monochrome grid artwork for custom `.wgsl`/`.glsl` shader files.
pub fn custom_shader_placeholder() -> Handle {
    let mut rgba = vec![0u8; (THUMB_W * THUMB_H * 4) as usize];
    for y in 0..THUMB_H {
        let v = y as f32 / THUMB_H as f32;
        for x in 0..THUMB_W {
            let u = x as f32 / THUMB_W as f32;
            let dx = u - 0.5;
            let dy = v - 0.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let base = 0.075 + 0.045 * (1.0 - (dist * 1.9).clamp(0.0, 1.0));
            let grid_x = (x % 24 == 0) as u8 as f32;
            let grid_y = (y % 24 == 0) as u8 as f32;
            let line = (grid_x.max(grid_y)) * 0.055;
            let wave = (-(v - (0.5 + (u * 8.0).sin() * 0.14)).abs() * 24.0).exp() * 0.22;
            let lum = (base + line + wave).clamp(0.0, 1.0);
            let c = (lum * 255.0) as u8;
            let idx = ((y * THUMB_W + x) * 4) as usize;
            rgba[idx] = c;
            rgba[idx + 1] = c;
            rgba[idx + 2] = (c as u16 + 3).min(255) as u8;
            rgba[idx + 3] = 255;
        }
    }
    Handle::from_rgba(THUMB_W, THUMB_H, rgba)
}

pub fn source_cache_key(source: &WallpaperSource) -> String {
    match source {
        WallpaperSource::BuiltinShader { shader } => format!("builtin:{}", shader.slug()),
        WallpaperSource::Video { path }
        | WallpaperSource::Image { path }
        | WallpaperSource::Gif { path }
        | WallpaperSource::CustomShader { path } => path.to_string_lossy().to_string(),
    }
}

pub async fn load_or_generate_thumbnail(path: PathBuf, kind: WallpaperKind) -> Option<Handle> {
    if kind == WallpaperKind::CustomShader {
        return Some(custom_shader_placeholder());
    }

    tokio::task::spawn_blocking(move || generate_thumbnail_blocking(&path, kind))
        .await
        .ok()
        .flatten()
}

fn generate_thumbnail_blocking(path: &Path, kind: WallpaperKind) -> Option<Handle> {
    let cache_dir = dirs::cache_dir()?.join("lumerust").join("thumbs");
    let _ = std::fs::create_dir_all(&cache_dir);

    let cache_file = cache_dir.join(format!("{:016x}.jpg", hash_file_identity(path)));
    if cache_file.exists()
        && let Ok(img) = image::open(&cache_file)
    {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        return Some(Handle::from_rgba(w, h, rgba.into_raw()));
    }

    match kind {
        WallpaperKind::Image | WallpaperKind::Gif => {
            let img = image::open(path).ok()?;
            let cropped = crop_and_resize_16_9(img.to_rgba8(), THUMB_W, THUMB_H);
            let _ = image::DynamicImage::ImageRgba8(cropped.clone())
                .to_rgb8()
                .save(&cache_file);
            Some(Handle::from_rgba(THUMB_W, THUMB_H, cropped.into_raw()))
        }
        WallpaperKind::Video => {
            let ok_1s = run_ffmpeg_thumb(path, &cache_file, "00:00:01");
            if !ok_1s {
                let _ = run_ffmpeg_thumb(path, &cache_file, "00:00:00");
            }
            if cache_file.exists()
                && let Ok(img) = image::open(&cache_file)
            {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                return Some(Handle::from_rgba(w, h, rgba.into_raw()));
            }
            None
        }
        WallpaperKind::CustomShader | WallpaperKind::BuiltinShader => None,
    }
}

fn run_ffmpeg_thumb(input: &Path, output: &Path, seek: &str) -> bool {
    Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-ss", seek, "-i"])
        .arg(input)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={THUMB_W}:{THUMB_H}:force_original_aspect_ratio=increase,crop={THUMB_W}:{THUMB_H}"),
            "-q:v",
            "4",
        ])
        .arg(output)
        .status()
        .is_ok_and(|s| s.success())
        && output.exists()
}

fn crop_and_resize_16_9(src: RgbaImage, tw: u32, th: u32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 {
        return ImageBuffer::from_pixel(tw, th, Rgba([22, 22, 26, 255]));
    }
    let src_ratio = sw as f32 / sh as f32;
    let dst_ratio = tw as f32 / th as f32;

    let (crop_x, crop_y, crop_w, crop_h) = if src_ratio > dst_ratio {
        let cw = ((sh as f32 * dst_ratio).round() as u32).clamp(1, sw);
        ((sw - cw) / 2, 0, cw, sh)
    } else {
        let ch = ((sw as f32 / dst_ratio).round() as u32).clamp(1, sh);
        (0, (sh - ch) / 2, sw, ch)
    };

    let cropped = image::imageops::crop_imm(&src, crop_x, crop_y, crop_w, crop_h).to_image();
    image::imageops::resize(&cropped, tw, th, FilterType::Triangle)
}

fn hash_file_identity(path: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    if let Ok(meta) = std::fs::metadata(path) {
        meta.len().hash(&mut hasher);
        if let Ok(mtime) = meta.modified()
            && let Ok(dur) = mtime.duration_since(UNIX_EPOCH)
        {
            dur.as_secs().hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn sd_rounded_box(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn aurora_pixel(u: f32, v: f32, t: f32) -> (f32, f32, f32) {
    let mut r = lerp(0.02, 0.05, v);
    let mut g = lerp(0.04, 0.08, v);
    let mut b = lerp(0.09, 0.14, v);

    let w1 = (u * 4.2 + t * 1.1).sin() * 0.12 + (u * 9.0 - t * 0.7).sin() * 0.04;
    let b1 = (-(v - (0.38 + w1)).abs() * 9.5).exp() * 0.65;
    let w2 = (u * 3.1 - t * 0.85).cos() * 0.14 + (u * 6.5 + t * 0.5).sin() * 0.05;
    let b2 = (-(v - (0.48 + w2)).abs() * 8.0).exp() * 0.55;
    let w3 = (u * 5.4 + t * 0.65).sin() * 0.09;
    let b3 = (-(v - (0.30 + w3)).abs() * 12.0).exp() * 0.42;

    let shimmer = 0.85 + 0.15 * (u * 32.0 + t * 2.5).sin();
    r += (0.08 * b1 + 0.22 * b2 + 0.58 * b3) * shimmer;
    g += (0.85 * b1 + 0.52 * b2 + 0.28 * b3) * shimmer;
    b += (0.62 * b1 + 0.96 * b2 + 0.90 * b3) * shimmer;

    let d = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
    let vig = 1.0 - smoothstep(0.45, 0.95, d) * 0.35;
    (r * vig, g * vig, b * vig)
}

fn hash21(px: f32, py: f32) -> f32 {
    let mut qx = (px * 123.34).fract();
    let mut qy = (py * 456.21).fract();
    if qx < 0.0 {
        qx += 1.0;
    }
    if qy < 0.0 {
        qy += 1.0;
    }
    let d = qx * (qx + 45.32) + qy * (qy + 45.32);
    qx += d;
    qy += d;
    let v = (qx * qy).fract();
    if v < 0.0 { v + 1.0 } else { v }
}

fn value_noise(px: f32, py: f32) -> f32 {
    let ix = px.floor();
    let iy = py.floor();
    let fx = px - ix;
    let fy = py - iy;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash21(ix, iy);
    let b = hash21(ix + 1.0, iy);
    let c = hash21(ix, iy + 1.0);
    let d = hash21(ix + 1.0, iy + 1.0);
    lerp(lerp(a, b, ux), lerp(c, d, ux), uy)
}

fn fbm(mut px: f32, mut py: f32) -> f32 {
    let mut val = 0.0;
    let mut amp = 0.5;
    for _ in 0..4 {
        val += amp * value_noise(px, py);
        px = px * 2.03 + 1.7;
        py = py * 2.03 + 9.2;
        amp *= 0.5;
    }
    val
}

fn nebula_pixel(u: f32, v: f32) -> (f32, f32, f32) {
    let aspect = THUMB_W as f32 / THUMB_H as f32;
    let px = (u - 0.5) * aspect;
    let py = v - 0.5;
    let n1 = fbm(px * 2.6 + 0.3, py * 2.6 - 0.2);
    let n2 = fbm(px * 4.2 + n1 * 1.4 - 0.1, py * 4.2 + n1 * 0.9 + 0.15);

    let m1 = smoothstep(0.25, 0.78, n1);
    let m2 = smoothstep(0.45, 0.85, n2) * 0.65;
    let m3 = (n1 * n2).max(0.0).powf(2.4) * 0.8;

    let mut r = lerp(0.03, 0.18, m1);
    let mut g = lerp(0.02, 0.14, m1);
    let mut b = lerp(0.07, 0.48, m1);

    r = lerp(r, 0.06, m2) + 0.72 * m3;
    g = lerp(g, 0.55, m2) + 0.20 * m3;
    b = lerp(b, 0.66, m2) + 0.46 * m3;

    let sx = (u * 90.0).floor();
    let sy = (v * 52.0).floor();
    let sr = hash21(sx, sy);
    if sr > 0.985 {
        let tw = 0.55 + 0.45 * (sr * 100.0).sin();
        r += 0.9 * tw;
        g += 0.95 * tw;
        b += 1.0 * tw;
    }

    (r, g, b)
}

fn cyber_grid_pixel(u: f32, v: f32) -> (f32, f32, f32) {
    let horizon = 0.44;
    if v < horizon {
        let k = (v / horizon).clamp(0.0, 1.0);
        let mut r = lerp(0.04, 0.24, k);
        let mut g = lerp(0.02, 0.06, k);
        let mut b = lerp(0.10, 0.28, k);

        let aspect = THUMB_W as f32 / THUMB_H as f32;
        let dx = (u - 0.5) * aspect;
        let dy = v - (horizon - 0.11);
        let d = (dx * dx + dy * dy).sqrt();
        let sun = smoothstep(0.19, 0.175, d);
        let stripe = if (v * 42.0).fract() > 0.25 { 1.0 } else { 0.0 };
        let sk = ((horizon - v) * 4.0).clamp(0.0, 1.0);
        let mask = sun * lerp(1.0, stripe, smoothstep(horizon - 0.12, horizon, v));
        r = lerp(r, 1.0, mask) + 0.95 * (-d * 6.5).exp() * 0.35;
        g = lerp(g, lerp(0.25, 0.78, sk), mask) + 0.25 * (-d * 6.5).exp() * 0.35;
        b = lerp(b, lerp(0.55, 0.22, sk), mask) + 0.60 * (-d * 6.5).exp() * 0.35;
        (r, g, b)
    } else {
        let depth = (v - horizon).max(0.008);
        let gx = (u - 0.5) / depth * 1.4;
        let gz = 0.45 / depth + 1.2;
        let lx = ((gx - 0.5).fract().abs() - 0.5).abs();
        let lz = ((gz - 0.5).fract().abs() - 0.5).abs();
        let grid_x = smoothstep(0.055, 0.012, lx);
        let grid_z = smoothstep(0.075, 0.016, lz);
        let grid = grid_x.max(grid_z) * smoothstep(0.0, 0.14, depth) * 0.85;
        let glow = (-depth * 14.0).exp() * 0.6;
        (
            lerp(0.03, 0.10, grid) + 0.55 * glow,
            lerp(0.02, 0.88, grid) + 0.12 * glow,
            lerp(0.08, 0.95, grid) + 0.65 * glow,
        )
    }
}
