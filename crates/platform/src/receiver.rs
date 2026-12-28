//! The battery of a mouse on its own USB receiver. Windows does not know it, so the mouse is asked, with the two
//! requests for reading that the maker's own page uses. Nothing here changes a setting of the mouse.
//! The protocol is described in the Linux driver for Pulsar mice; ATK and VXE speak the same one.
use crate::net::{Bluetooth, Power, Via};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

/// Maker and product, as in the path of the device. The receiver first, then the same mouse on its cable.
const KNOWN: &[(&str, &str, Via)] = &[("vid_373b&pid_1085", "VXE R1 SE+ mouse", Via::Receiver), ("vid_3554&pid_f58f", "VXE R1 SE+ mouse", Via::Cable)];
const REPORT: u8 = 8;
const LEN: usize = 17;
const REACHABLE: u8 = 3;
const POWER: u8 = 4;
type Packet = [u8; LEN];
/// A mouse that lies still falls asleep and says nothing, so its last level stays for a while.
const KEEP: Duration = Duration::from_secs(12 * 3600);
static LAST: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

fn remember(last: &mut Option<(u8, Instant)>, level: Option<u8>, now: Instant) -> Option<u8> {
    if let Some(v) = level {
        *last = Some((v, now));
    }
    last.filter(|(_, at)| now.duration_since(*at) < KEEP).map(|(v, _)| v)
}

fn check(p: &Packet) -> u8 {
    p[..LEN - 1].iter().fold(0x55, |a: u8, b| a.wrapping_sub(*b))
}
fn request(command: u8) -> Packet {
    let mut p = [0; LEN];
    (p[0], p[1]) = (REPORT, command);
    p[LEN - 1] = check(&p);
    p
}
/// What a reply to this command says, or `None` when it is something else. For the battery that is the level and
/// whether it charges.
fn answer(command: u8, p: &Packet) -> Option<(u8, bool)> {
    (p[0] == REPORT && p[1] == command && p[LEN - 1] == check(p)).then_some((p[6], p[7] == 1))
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn paths() -> Vec<String> {
    unsafe {
        let (hid, mut len) = (HidD_GetHidGuid(), 0);
        if CM_Get_Device_Interface_List_SizeW(&mut len, &hid, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        let mut all = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(&hid, None, &mut all, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        all.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).collect()
    }
}
fn open(path: &str, access: u32) -> Option<Handle> {
    unsafe { CreateFileW(&HSTRING::from(path), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None) }.ok().map(Handle)
}
/// One device shows up as several; only the maker's own one takes the requests.
fn listens(path: &str) -> bool {
    let Some(h) = open(path, 0) else { return false };
    unsafe {
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(h.0, &mut data) {
            return false;
        }
        let mut caps = HIDP_CAPS::default();
        let ok = HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
        HidD_FreePreparsedData(data);
        ok && caps.UsagePage >= 0xFF00 && caps.InputReportByteLength as usize == LEN && caps.OutputReportByteLength as usize == LEN
    }
}
fn ask(h: &Handle, command: u8) -> Option<(u8, bool)> {
    let event = Handle(unsafe { CreateEventW(None, true, false, None) }.ok()?);
    let mut sent = false;
    // News of the mouse and replies to other programs arrive here as well.
    for _ in 0..4 {
        let mut p: Packet = [0; LEN];
        let mut o = OVERLAPPED { hEvent: event.0, ..Default::default() };
        let mut n = 0;
        unsafe {
            if let Err(e) = ReadFile(h.0, Some(&mut p), None, Some(&mut o)) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return None;
                }
            }
            let ok = sent || HidD_SetOutputReport(h.0, request(command).as_ptr().cast(), LEN as u32);
            sent = true;
            let came = ok && WaitForSingleObject(event.0, 300) == WAIT_OBJECT_0;
            if !came {
                let _ = CancelIoEx(h.0, Some(&o));
            }
            // Also after cancelling: until then the buffer belongs to Windows.
            let read = GetOverlappedResult(h.0, &o, &mut n, true);
            if !came || read.is_err() {
                return None;
            }
        }
        if let Some(v) = answer(command, &p) {
            return Some(v);
        }
    }
    None
}

/// The mouse whose receiver or cable is plugged in.
pub fn devices() -> Vec<Bluetooth> {
    let all = paths();
    let mut out: Vec<Bluetooth> = vec![];
    for (id, name, via) in KNOWN {
        let Some(path) = all.iter().find(|p| p.to_ascii_lowercase().contains(id) && listens(p)) else { continue };
        let battery = open(path, GENERIC_READ.0 | GENERIC_WRITE.0).and_then(|h| {
            // A mouse that is off or asleep has nothing new to say.
            (ask(&h, REACHABLE)?.0 == 1).then(|| ask(&h, POWER)).flatten().filter(|v| v.0 <= 100)
        });
        let power = Power { live: battery.is_some(), charging: battery.is_some_and(|b| b.1 || *via == Via::Cable), via: *via };
        let found = Bluetooth { name: name.to_string(), connected: battery.is_some(), battery: battery.map(|b| b.0), power, ..Default::default() };
        match out.iter_mut().find(|d| d.name == found.name) {
            Some(d) if !d.connected => *d = found,
            Some(_) => {}
            None => out.push(found),
        }
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(d) = out.first_mut() {
        d.battery = remember(&mut last, d.battery, Instant::now());
        d.connected = d.battery.is_some();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_replies() {
        assert_eq!(request(POWER), [8, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x49]);
        // As a VXE R1 SE+ said it: 45 %, not on the cable, 3819 mV.
        let mut p: Packet = [8, 4, 0, 0, 0, 2, 0x2D, 0, 0x0E, 0xEB, 0, 0, 0, 0, 0, 0, 0x21];
        assert_eq!((answer(POWER, &p), answer(REACHABLE, &p)), (Some((45, false)), None));
        // And as it says it on the cable.
        let mut on = p;
        (on[7], on[16]) = (1, 0x20);
        assert_eq!(answer(POWER, &on), Some((45, true)));
        p[6] = 46;
        assert_eq!(answer(POWER, &p), None);
        assert_eq!(answer(REACHABLE, &[8, 3, 0, 0, 0, 1, 1, 0x14, 0x28, 0xA1, 0, 0, 0, 0, 0, 0, 0x6B]).map(|a| a.0), Some(1));
    }
    #[test]
    fn a_sleeping_mouse_keeps_its_level_for_a_while() {
        let (t, mut last) = (Instant::now(), None);
        assert_eq!(remember(&mut last, None, t), None);
        assert_eq!(remember(&mut last, Some(45), t), Some(45));
        assert_eq!(remember(&mut last, None, t + KEEP / 2), Some(45));
        assert_eq!(remember(&mut last, Some(44), t + KEEP / 2), Some(44));
        assert_eq!(remember(&mut last, None, t + KEEP * 2), None);
    }
    /// With such a mouse plugged in: `cargo test -p smooth-platform receiver -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn the_mouse_answers() {
        let t = std::time::Instant::now();
        println!("{:?} in {:?}", devices(), t.elapsed());
    }
}
