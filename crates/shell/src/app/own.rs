//! What this build adds to `app.rs`, apart from it so that releases can change that file freely.
use super::*;
use smooth_core::known::{self, Known};
use smooth_core::levels::History;

pub(super) fn explorer_bar() -> isize {
    taskbar::explorer_bars().first().map_or(0, |h| h.0 as isize)
}

/// The batteries of the last days. The first time those that BatteryHub has written down, if it is there.
pub(super) fn levels() -> History {
    let Some(b) = bytes(&file("levels.bin")) else {
        let mut own = History::default();
        let theirs = std::env::var_os("LOCALAPPDATA").and_then(|d| bytes(&PathBuf::from(d).join(r"BatteryHub\Taskbar\History.bin")));
        own.take_over(History::decode(&theirs.unwrap_or_default()), name);
        return own;
    };
    History::decode(&b)
}
/// `None` when there is no such file. One that is busy is tried again.
fn bytes(at: &std::path::Path) -> Option<Vec<u8>> {
    for wait in [0, 50, 200, 600] {
        std::thread::sleep(Duration::from_millis(wait));
        match std::fs::read(at) {
            Ok(b) => return Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    None
}
/// What we call a device of BatteryHub. `#` is a part of one.
fn name(key: &str) -> Option<String> {
    match key {
        "compx:r1se" => Some("VXE R1 SE+ mouse".into()),
        _ => key.strip_prefix("airpods:").and_then(|k| k.split_once(':')).map(|k| k.1.to_string()).filter(|n| !n.contains('#')),
    }
}

impl App {
    /// The devices have been asked. What they said is written down for the panel.
    pub(super) fn keep_levels(&mut self) {
        let (net, mut news) = (&self.st.net, false);
        for d in net.devices.iter().filter(|d| d.power.live) {
            if let Some(v) = d.level() {
                news |= self.st.levels.record(&d.name, net.read, v, d.power.charging);
            }
        }
        if news {
            static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let b = self.st.levels.encode();
            util::thread("levels", move || {
                let _turn = TURN.lock();
                let _ = store::write_atomic(&file("levels.bin"), &b);
            });
        }
    }
    /// Nothing else gets at the program while this runs.
    pub(super) fn alone<T>(f: impl FnOnce() -> T) -> T {
        let was = BUSY.replace(true);
        let r = f();
        BUSY.set(was);
        r
    }
    /// One round of the loop, from inside a loop of Windows.
    pub(super) fn pump() {
        let me = ME.get();
        if me.is_null() || BUSY.get() {
            return;
        }
        Self::alone(|| unsafe {
            (*me).work();
            (*me).settle();
        });
    }
    /// Everything that has happened, and what is due.
    pub(super) fn work(&mut self) {
        while let Some(e) = win::next() {
            self.event(e);
        }
        self.link.awake();
        while let Ok(m) = self.rx.try_recv() {
            self.message(m);
        }
        let now = Instant::now();
        let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
        for t in due {
            self.cancel(t);
            self.tick(t);
        }
    }
    /// Another colour behind the bar. Its tiles are drawn again only if they change with it: that cannot be done without a jump.
    pub(super) fn recoat(&mut self, change: impl FnOnce(&mut State)) {
        let look = |a: &Self| a.st.bar_finishes(a.screens.iter().filter(|s| !s.is_desk()).map(|s| s.m.id));
        let was = look(self);
        change(&mut self.st);
        if look(self) != was {
            return self.restyle();
        }
        for s in &mut self.screens {
            let _ = s.fill(&self.st, self.motion);
        }
        self.dirty |= topic::VIEW;
    }
    pub(super) fn build_screens(&mut self) -> Result<()> {
        let mut screens = Vec::new();
        self.st.displays = util::monitors().into_iter().map(crate::context::DisplayInfo::new).collect();
        for m in self.monitors() {
            let mut screen = Overlay::new(&self.gfx, &self.st, &m)?;
            // Only publish a screen after both base styles are usable.
            screen.restyle(&self.st, self.motion, &self.walls)?;
            screens.push(screen);
        }
        self.screens = screens;
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.dirty = topic::ALL;
        self.reserve();
        Ok(())
    }
    /// Hear at once when the window in front is moved or maximised, if that changes the bar.
    pub(super) fn follow(&self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || self.fills(), Relaxed);
    }
    pub(super) fn fills(&self) -> bool {
        self.st.cfg.general.replace_taskbar && self.st.cfg.context.fills(&self.st.cfg.bar)
    }
    /// What the window of the settings shows, if it is there.
    pub fn desk(&self) -> Option<&What> {
        self.shown.desk.as_ref().map(|p| &p.what)
    }
    /// Is this a window of the bar and its panels? The settings are a window like those of other programs.
    pub(super) fn ours(&self, h: isize) -> bool {
        self.screens.iter().any(|s| s.input == h && !s.is_desk())
    }
    /// Show a page of the settings in their window.
    pub(super) fn open_desk(&mut self, what: What) {
        self.close(false);
        self.cancel(Tick::Unhover);
        self.show_focus(None);
        self.set_field(None);
        self.st.drafts.remove(&Field::FindSetting);
        self.st.editor.highlight = None;
        let fresh = self.desk() != Some(&what);
        self.shown.desk = Some(Panel { what: what.clone(), monitor: DESK, from: Rect::default() });
        if fresh {
            self.prepare(&what);
        }
        if !self.screens.iter().any(Overlay::is_desk) {
            let (w, h) = (crate::views::settings::W, crate::views::settings::H);
            let k = self.st.size_on(DESK).factor();
            let made = win::settings(&format!("{} – {}", tr("Settings"), smooth_core::APP), w * k, h * k).and_then(|h| Overlay::desk(&self.gfx, &self.st, h)).and_then(|mut s| {
                s.restyle(&self.st, self.motion, &self.walls)?;
                // Painted before it is shown.
                s.refresh(&self.st, self.motion, &self.shown, topic::ALL)?;
                Ok(s)
            });
            match made {
                Ok(s) => self.screens.push(s),
                Err(_) => {
                    self.shown.desk = None;
                    self.after(Tick::Display, 400);
                    self.failed = self.failed.max(1);
                    return;
                }
            }
            self.caption();
        }
        self.dirty |= topic::VIEW;
        if let Some(h) = self.screen(DESK).map(|s| s.input) {
            win::present(h);
            if !self.run.hands_off {
                win::focus(h);
            }
            self.at_desk = true;
        }
        self.after(Tick::Windows, 60);
    }
    pub fn close_desk(&mut self) {
        if self.shown.desk.is_none() {
            return;
        }
        let window = self.screen(DESK).map_or(0, |s| s.input);
        if self.at_desk {
            self.set_field(None);
        }
        self.shown.desk = None;
        self.at_desk = false;
        self.cancel_design();
        self.st.drafts.remove(&Field::FindSetting);
        self.st.editor.highlight = None;
        if self.shown.menu.as_ref().is_some_and(|m| m.monitor == DESK) {
            self.close_menu();
        }
        self.shown.tip.take_if(|t| t.monitor == DESK);
        self.focus.take_if(|f| f.0 == window);
        self.hover.take_if(|f| f.0 == window);
        self.pointer.take_if(|f| f.0 == window);
        self.screens.retain(|s| !s.is_desk());
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        self.after(Tick::Windows, 60);
    }
    /// Its title bar has the colour of the page.
    pub(super) fn caption(&self) {
        if let Some(s) = self.screens.iter().find(|s| s.is_desk()) {
            let p = self.st.palette(&What::Settings(Page::General), DESK);
            win::caption(s.input, p.dark, p.solid, p.text);
        }
    }
    /// Our icon next to those of other programs.
    pub(super) fn icon(&self, on: bool) -> Option<std::thread::JoinHandle<()>> {
        (!self.run.hands_off).then(|| win::icon(self.host, on))
    }
    /// Smooth itself has a new version. That is only told, once: its changes do not fit in here by themselves.
    /// Start with the apps and pins of last time, so that the buttons have their places at once.
    pub(super) fn recall(&mut self) {
        let known: Known = store::load(&file("known.json"));
        (self.st.taskbar_pins, self.st.shortcuts) = (known.names(), known.shortcuts());
        self.st.apps = known.apps.into_iter().map(|a| os::apps::App { id: a.id, name: a.name, target: a.target, place: a.place, ..Default::default() }).collect();
    }
    /// Change something about the power plan and find out how it is. Windows takes a tenth of a second to say so, and
    /// a panel that is about to open must not wait for that.
    pub fn plans(&self, first: impl FnOnce() + Send + 'static) {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let link = self.link.clone();
        util::thread("plans", move || {
            let _turn = TURN.lock();
            first();
            link.send(Msg::Plans(power::mode(), power::plans()));
        });
    }
    /// Keep them for the next start.
    pub(super) fn remember(&self) {
        if self.st.apps.is_empty() {
            return;
        }
        let apps = self.st.apps.iter().map(|a| known::App { id: a.id.clone(), name: a.name.clone(), target: a.target.clone(), place: a.place.clone() }).collect();
        let known = Known { apps, pins: self.st.shortcuts.iter().map(known::Pin::from).collect() };
        util::thread("known", move || {
            let at = file("known.json");
            if store::load::<Known>(&at) != known {
                let _ = store::save(&at, &known);
            }
        });
    }
    /// The screen goes on or off, or is locked. Windows may do things to windows then without a word about the screens.
    pub(super) fn lit(&mut self, on: bool) {
        if on && !self.visible {
            self.woken = true;
            self.after(Tick::Display, 800);
        }
    }
    /// The screens are what they were. See to it that the bar still covers them, and paint it anew after a pause.
    pub(super) fn put_back(&mut self) {
        let astray = self.screens.iter().filter(|s| !s.is_desk()).fold(false, |any, s| s.put_back() | any);
        if std::mem::take(&mut self.woken) || astray {
            self.restyle();
            self.reserve();
        }
    }
    /// End and come back. The next copy is started first, so that it can also end this one if it does not get there itself.
    pub fn restart(&mut self) {
        match crate::guard::next(self.run.trial) {
            Ok(()) => self.quit(),
            Err(e) => self.say(tr("That did not work"), &e.to_string()),
        }
    }
    /// After an update: what the release has changed too and is still ours.
    pub(super) fn say_kept(&mut self) {
        let Some((file, n)) = crate::update::kept() else { return };
        self.say_update(&tr("{} places stay as you changed them").replace("{}", &n.to_string()), tr("The new version has changed them too. Click to see the list"));
        if let Some(t) = &mut self.st.toast {
            t.to = To::Page(file.to_string_lossy().into_owned());
        }
    }
    pub(super) fn origin(&mut self, r: smooth_core::release::Release) {
        let (v, page) = (r.version, r.page.clone());
        self.st.update.origin = Some(r);
        self.dirty |= topic::UPDATE;
        if self.quiet() || self.game || self.st.toast.is_some() || !self.memory.tell_origin(v) {
            return;
        }
        let _ = store::save(&crate::update::memory_file(), &self.memory);
        self.say_update(&tr("Original Smooth {} is out").replace("{}", &v.to_string()), tr("Click to see what is new"));
        if let Some(t) = &mut self.st.toast {
            t.to = To::Page(page);
        }
    }
}
