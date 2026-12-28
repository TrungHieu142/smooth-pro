//! Batteries of AirPods. Windows is not told, but they broadcast them to anything nearby, as tenths.
//! Listening only: nothing is sent. Those that are not connected to this computer have to be right beside it.
use crate::net::Bluetooth;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::DataReader;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;

const APPLE: u16 = 0x004C;
/// Long enough to hear them once, and seldom enough not to matter.
const LISTEN: Duration = Duration::from_secs(4);
const AGAIN: Duration = Duration::from_secs(180);
const KEEP: Duration = Duration::from_secs(30 * 60);
/// Without a connection they may be on their way elsewhere, or somebody else's.
const KEEP_LOOSE: Duration = Duration::from_secs(10 * 60);
const BESIDE: i16 = -65;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pods {
    model: u16,
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
    /// The left and the right one.
    pub charging: [bool; 2],
}
static SEEN: Mutex<Option<(Pods, i16, Instant)>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

/// What they say beside the name of the maker.
fn read(d: &[u8]) -> Option<Pods> {
    if d.len() < 9 || d[0] != 0x07 || d[1] != 0x19 {
        return None;
    }
    let level = |n: u8| (n <= 10).then_some(n * 10);
    let (high, low) = (level(d[6] >> 4), level(d[6] & 15));
    // Whichever of them talks puts itself first.
    let (first, other) = (d[7] & 0x10 != 0, d[7] & 0x20 != 0);
    let (left, right, charging) = if d[5] & 0x20 == 0 { (high, low, [other, first]) } else { (low, high, [first, other]) };
    Some(Pods { model: u16::from_le_bytes([d[3], d[4]]), left, right, case: level(d[7] & 15), charging })
}
/// The model in the name Windows has for a paired device: `..._VID&0001004C_PID&2013\...`
fn model(id: &str) -> Option<u16> {
    let id = id.to_ascii_uppercase();
    let rest = id.split_once("004C_PID&")?.1;
    u16::from_str_radix(rest.get(..4)?, 16).ok()
}
/// Only these models are listened to, so that those of other people are left alone as far as possible.
fn paired() -> Vec<u16> {
    let flags = CM_GETIDLIST_FILTER_ENUMERATOR;
    let mut len = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut len, w!("BTHENUM"), flags) != CR_SUCCESS {
            return vec![];
        }
        let mut all = vec![0u16; len as usize];
        if CM_Get_Device_ID_ListW(w!("BTHENUM"), &mut all, flags) != CR_SUCCESS {
            return vec![];
        }
        let mut out: Vec<u16> = all.split(|c| *c == 0).filter_map(|s| model(&String::from_utf16_lossy(s))).collect();
        out.sort();
        out.dedup();
        out
    }
}
/// The nearest ones of these models.
fn listen(models: &[u16], time: Duration) -> Result<Option<(Pods, i16)>> {
    let watcher = BluetoothLEAdvertisementWatcher::new()?;
    watcher.SetScanningMode(BluetoothLEScanningMode::Passive)?;
    let maker = BluetoothLEManufacturerData::new()?;
    maker.SetCompanyId(APPLE)?;
    watcher.AdvertisementFilter()?.Advertisement()?.ManufacturerData()?.Append(&maker)?;
    let (tx, rx) = channel();
    let token = watcher.Received(&TypedEventHandler::new(move |_, e: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
        let e = e.ok()?;
        for m in e.Advertisement()?.GetManufacturerDataByCompanyId(APPLE)? {
            let b = m.Data()?;
            let mut d = vec![0u8; b.Length()? as usize];
            DataReader::FromBuffer(&b)?.ReadBytes(&mut d)?;
            if let Some(p) = read(&d) {
                let _ = tx.send((e.RawSignalStrengthInDBm()?, p));
            }
        }
        Ok(())
    }))?;
    watcher.Start()?;
    let until = Instant::now() + time;
    let mut best: Option<(Pods, i16)> = None;
    while let Ok((signal, p)) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if models.contains(&p.model) && best.is_none_or(|b| signal >= b.1) {
            best = Some((p, signal));
        }
    }
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    Ok(best)
}
fn ours(d: &Bluetooth) -> bool {
    d.name.to_lowercase().contains("airpods")
}

/// Fill in what was heard last, and listen again now and then. `tell` is called when there is news.
pub fn update(devices: &mut [Bluetooth], tell: impl FnOnce() + Send + 'static) {
    // The connected ones come first.
    let Some(d) = devices.iter_mut().find(|d| ours(d)) else { return };
    let seen = *SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, _, at)) = seen.filter(|s| counts(d.connected, s.1, s.2.elapsed())) {
        fill(d, p);
        d.power.live = at.elapsed() < LISTEN * 2;
    }
    if seen.is_some_and(|s| s.2.elapsed() < AGAIN) || BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let heard = listen(&paired(), LISTEN).ok().flatten();
        if let Some((p, signal)) = heard {
            *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((p, signal, Instant::now()));
        }
        BUSY.store(false, Relaxed);
        if heard.is_some() {
            tell();
        }
    });
}
fn counts(connected: bool, signal: i16, age: Duration) -> bool {
    age < KEEP && (connected || signal >= BESIDE && age < KEEP_LOOSE)
}
fn fill(d: &mut Bluetooth, p: Pods) {
    // The one that will be empty first counts.
    if let Some(v) = [p.left, p.right].into_iter().flatten().min().or(p.case) {
        (d.battery, d.pods) = (Some(v), Some(p));
        d.power.charging = [(p.left, p.charging[0]), (p.right, p.charging[1])].contains(&(Some(v), true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_they_broadcast() {
        let mut d = [0u8; 27];
        d[..9].copy_from_slice(&[0x07, 0x19, 0x01, 0x13, 0x20, 0x0B, 0xA8, 0x09, 0x00]);
        assert_eq!(read(&d), Some(Pods { model: 0x2013, left: Some(100), right: Some(80), case: Some(90), charging: [false; 2] }));
        d[7] = 0x19;
        assert_eq!(read(&d).map(|p| p.charging), Some([false, true]));
        d[5] = 0x2B;
        assert_eq!(read(&d).map(|p| (p.left, p.right)), Some((Some(80), Some(100))));
        // One in the closed case, and a case that says nothing.
        (d[6], d[7]) = (0xF8, 0x0F);
        assert_eq!(read(&d).map(|p| (p.left, p.right, p.case)), Some((Some(80), None, None)));
        assert_eq!((read(&d[..5]), read(&[0x10, 0x05, 1, 2, 3, 4, 5, 6, 7])), (None, None));
    }
    #[test]
    fn the_lower_one_counts() {
        let mut d = Bluetooth { name: "AirPods - Find My".into(), connected: true, ..Default::default() };
        fill(&mut d, Pods { left: Some(70), right: Some(40), case: Some(10), ..Default::default() });
        assert_eq!((d.battery, d.power.charging), (Some(40), false));
        fill(&mut d, Pods { left: Some(70), right: Some(40), charging: [false, true], ..Default::default() });
        assert_eq!((d.battery, d.power.charging), (Some(40), true));
        assert!(ours(&d) && d.level() == Some(40));
        d.connected = false;
        assert_eq!(d.level(), Some(40));
        assert_eq!(Bluetooth { pods: None, ..d }.level(), None);
        let minutes = |n: u64| Duration::from_secs(n * 60);
        assert!(counts(true, -90, minutes(20)) && !counts(true, -40, minutes(40)));
        assert!(counts(false, -50, minutes(5)) && !counts(false, -80, minutes(5)) && !counts(false, -50, minutes(15)));
        assert_eq!(model(r"BTHENUM\{0000110b-0000-1000-8000-00805f9b34fb}_VID&0001004C_PID&2013\7&1&0"), Some(0x2013));
        assert_eq!(model(r"BTHENUM\DEV_1\7"), None);
    }
    /// With them out of their case nearby: `cargo test -p smooth-platform airpods -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn they_are_heard() {
        println!("models {:04X?}, heard {:?}", paired(), listen(&paired(), Duration::from_secs(12)));
        println!("any {:?}", listen(&[0x2002, 0x200F, 0x200E, 0x2013, 0x2014, 0x2024, 0x2019, 0x201B], Duration::from_secs(8)));
    }
}
