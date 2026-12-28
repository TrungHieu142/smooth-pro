//! What this build adds to `icons.rs`, apart from it so that releases can change that file freely.
use super::*;

/// Whether a picture that is missing now may be there in a moment: icons of apps, not of files or the tray.
pub fn may_come(key: &str) -> bool {
    !key.is_empty() && !["preview:", BIG, "wall:", FACE, PROFILE_AVATAR, "logo:", "tray:"].iter().any(|p| key.starts_with(p)) && (!key.contains(":\\") || key.to_ascii_lowercase().ends_with(".exe"))
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn only_icons_of_apps_are_looked_for_again() {
        assert!(may_come("Microsoft.Office.WINWORD.EXE.15"));
        assert!(may_come(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Cloudflare\Cloudflare WARP.exe"));
        assert!(may_come(r"D:\Steam\steam.exe"));
        assert!(["", "tray:1", "face:x.png", "wall:x.jpg", r"preview:C:\a.exe", r"C:\a.png", "profile-avatar:profile:chrome.userdata.default", "logo:claude"].iter().all(|k| !may_come(k)));
    }
}
