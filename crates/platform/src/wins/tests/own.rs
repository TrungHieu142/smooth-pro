//! Tests of what this build adds to `wins.rs`.
use super::*;

#[test]
fn start_and_search_are_told_from_apps() {
    assert!(start_host(r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
    assert!(start_host(r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
    assert!(!start_host(r"C:\Windows\explorer.exe") && !start_host(""));
}
