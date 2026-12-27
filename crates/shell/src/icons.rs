//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::{apps, image};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Whether a picture that is missing now may be there in a moment: icons of apps, not of files or the tray.
pub fn may_come(key: &str) -> bool {
    !key.is_empty() && !["preview:", BIG, "wall:", FACE, "tray:"].iter().any(|p| key.starts_with(p)) && (!key.contains(":\\") || key.to_ascii_lowercase().ends_with(".exe"))
}

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_icons_of_apps_are_looked_for_again() {
        assert!(may_come("Microsoft.Office.WINWORD.EXE.15"));
        assert!(may_come(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Cloudflare\Cloudflare WARP.exe"));
        assert!(may_come(r"D:\Steam\steam.exe"));
        assert!(["", "tray:1", "face:x.png", "wall:x.jpg", r"preview:C:\a.exe", r"C:\a.png"].iter().all(|k| !may_come(k)));
    }
}
