//! What this build adds to `update.rs`, apart from it so that releases can change that file freely.
use super::*;

/// The folder a personal build was made in; `build-msi.ps1` says so. An update is merged and built there
/// (`cap-nhat.ps1`), because the published program would not have the changes.
pub(super) const SOURCE: Option<&str> = option_env!("SMOOTH_SOURCE");

pub fn from_source() -> bool {
    SOURCE.is_some()
}

/// Windows Installer replaces the published package, not the program itself.
pub fn possible() -> bool {
    from_source() || !cfg!(feature = "msi")
}

/// What is going on while an update is on its way.
pub fn at_work() -> &'static str {
    if from_source() {
        tr("Merging and building, this takes a few minutes")
    } else {
        tr("Fetching the new version")
    }
}

/// The script goes on alone when only installing is left, and starts the new program.
pub(super) fn rebuild(link: &Link, folder: &Path, r: &Release, trial: bool) -> Result<(), String> {
    let script = folder.join("cap-nhat.ps1");
    if trial || !script.is_file() {
        return Err(tr("The source folder of this build is missing: {}").replace("{}", &folder.to_string_lossy()));
    }
    let shell = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut c = Command::new(shell);
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(script).args(["-Version", &r.version.to_string()]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0 | BELOW_NORMAL_PRIORITY_CLASS.0);
    let mut p = c.spawn().map_err(|e| e.to_string())?;
    let lines = p.stdout.take().map(|o| std::io::BufRead::lines(std::io::BufReader::new(o)));
    for step in lines.into_iter().flatten().map_while(Result::ok).filter_map(|l| Step::read(&l)) {
        match step {
            Step::Part(v) => link.send(Msg::Fetched(v)),
            Step::Ready => return Ok(()),
            Step::Stopped(e) => return Err(e),
        }
    }
    Err(tr("The update stopped halfway").into())
}

/// The list `cap-nhat.ps1` has left of what stays ours in this version although the release has changed it, and how many
/// places are on it.
pub fn kept() -> Option<&'static (PathBuf, usize)> {
    static KEPT: std::sync::OnceLock<Option<(PathBuf, usize)>> = std::sync::OnceLock::new();
    KEPT.get_or_init(|| {
        let file = Path::new(SOURCE?).join("out").join(format!("bo-qua-{}.txt", release::Version::own()));
        let n = places(&std::fs::read_to_string(&file).ok()?);
        (n > 0).then_some((file, n))
    })
    .as_ref()
}
fn places(list: &str) -> usize {
    list.lines().filter(|l| l.starts_with("## ")).count()
}

#[cfg(test)]
mod tests {
    #[test]
    fn places_on_the_list_are_counted() {
        assert_eq!(super::places("\u{feff}Words first.\r\n\r\n## a.rs, one\r\nx\r\n    ## not this\r\n\r\n## b.rs, two\r\n"), 2);
        assert_eq!(super::places(""), 0);
    }
}
