//! The task that starts this program when its user signs in. No administrator is needed for a task of one's own.
use smooth_core::startup;
use windows::core::*;
use windows::Win32::Security::Authentication::Identity::{GetUserNameExW, NameSamCompatible};
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

fn folder() -> Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let own = VARIANT::default();
        s.Connect(&own, &own, &own, &own)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}
/// `PC\name`, as Windows knows the user.
fn account() -> Result<String> {
    let (mut b, mut n) = ([0u16; 512], 512u32);
    unsafe {
        if GetUserNameExW(NameSamCompatible, Some(PWSTR(b.as_mut_ptr())), &mut n) {
            Ok(String::from_utf16_lossy(&b[..n as usize]))
        } else {
            Err(Error::from_thread())
        }
    }
}

/// Is there a task that starts this program?
pub fn is_set(name: &str, exe: &str) -> bool {
    folder().and_then(|f| unsafe { f.GetTask(&BSTR::from(name))?.Xml() }).is_ok_and(|xml| startup::starts(&xml.to_string(), exe))
}
pub fn set(name: &str, exe: &str, about: &str) -> Result<()> {
    let (xml, none) = (startup::task(&account()?, exe, about), VARIANT::default());
    unsafe { folder()?.RegisterTask(&BSTR::from(name), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(|_| ()) }
}
pub fn remove(name: &str) {
    let _ = folder().and_then(|f| unsafe { f.DeleteTask(&BSTR::from(name), 0) });
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_takes_the_task_and_forgets_it() {
        // What it starts does not exist, and it is gone again at once.
        let (name, exe) = (format!("Smooth Pro test {}", std::process::id()), r"C:\No & where\smooth.exe");
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        assert!(!super::is_set(&name, exe));
        super::set(&name, exe, "test").unwrap();
        let there = super::is_set(&name, exe);
        super::remove(&name);
        assert!(there && !super::is_set(&name, exe));
    }
}
