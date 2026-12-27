//! Being there right after signing in. Explorer starts the programs of the startup folder and the registry one after
//! the other and waits for each, which can take minutes. A task of the user's own does not stand in that line.

/// What the program is started with then.
pub const OPTION: &str = "--startup";

fn text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn command(exe: &str) -> String {
    format!("<Command>{}</Command>", text(exe))
}

/// The task as Windows wants it described. It needs no rights beyond those of the user, runs on battery as well and
/// is never ended for taking long. Without a priority it would run below everything else.
pub fn task(user: &str, exe: &str, about: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>{about}</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec>{command}<Arguments>{OPTION}</Arguments></Exec></Actions>
</Task>"#,
        about = text(about),
        user = text(user),
        command = command(exe),
    )
}
/// Does the task Windows has start this program?
pub fn starts(task: &str, exe: &str) -> bool {
    task.to_lowercase().contains(&command(exe).to_lowercase()) && task.contains(OPTION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_is_known_again() {
        let exe = r"C:\Users\Tom & Co\Programs\smooth.exe";
        let t = task(r"PC\Tom & Co", exe, "a < b");
        assert!(t.contains(r"<UserId>PC\Tom &amp; Co</UserId>") && t.contains("a &lt; b") && !t.contains("& "));
        assert!(starts(&t, &exe.to_uppercase()));
        assert!(!starts(&t, r"C:\Other\smooth.exe") && !starts("", exe));
        assert!(!starts(&t.replace(OPTION, ""), exe));
        // The default would be 7: less of the processor and the disk than any other program.
        assert!(t.contains("<Priority>4</Priority>") && t.contains("PT0S"));
    }
}
