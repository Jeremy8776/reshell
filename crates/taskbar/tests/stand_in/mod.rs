//! A taskbar for the tests: a folder with files. What they mean is at the top of `recovery.rs`.
use reshell_taskbar::*;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Foundation::RECT;

pub struct StandIn(pub PathBuf);

/// A strip at the bottom of a screen that is 1000 high, above a taskbar of 48 while that shows, or while the file `late` says
/// that it has not left this screen yet. It is a file with its upper and lower side.
struct Strip48(StandIn, PathBuf, RECT);

impl Strip for Strip48 {
    fn keep(&mut self, screen: RECT, _: Edge, thick: i32) {
        let gone = self.0.has("hidden") && !self.0.has("late");
        let bottom = screen.bottom - if gone { 0 } else { 48 };
        if self.2.bottom == bottom && self.2.top == bottom - thick {
            return;
        }
        self.2 = RECT { top: bottom - thick, bottom, ..screen };
        fs::write(&self.1, format!("{} {bottom}", bottom - thick)).unwrap();
    }
    fn strip(&self) -> RECT {
        self.2
    }
}

impl Drop for Strip48 {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.1);
    }
}

impl StandIn {
    pub fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }
    pub fn put(&self, name: &str) {
        fs::write(self.0.join(name), "").unwrap();
    }
    pub fn take(&self, name: &str) {
        fs::remove_file(self.0.join(name)).unwrap();
    }
    /// Explorer hangs for as long as the file `hung` is there, and so does everyone who asks it something.
    pub fn answers(&self) {
        while self.has("hung") {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    /// Reshell's way to everything, with a guard as it really is.
    pub fn keeper(&self) -> Keeper {
        self.keeper_with(self.note())
    }
    pub fn keeper_with(&self, note: Note) -> Keeper {
        let (bar, folder) = (StandIn(self.0.clone()), self.0.clone());
        Keeper::start(bar, note, move || crate::play("guard", &folder), || {}).unwrap()
    }
    pub fn note(&self) -> Note {
        Note(self.0.join("data").join("note.txt"))
    }
}

impl Taskbar for StandIn {
    fn window(&self) -> Option<isize> {
        (!self.has("absent")).then_some(if self.has("restarted") { 2 } else { 1 })
    }
    fn auto_hide(&self) -> bool {
        self.answers();
        self.present() && self.has("hidden")
    }
    fn set_auto_hide(&self, on: bool) {
        self.answers();
        if self.has("stubborn") {
            return;
        }
        let file = self.0.join("hidden");
        let _ = if on { fs::write(file, "") } else { fs::remove_file(file) };
    }
    fn flashing(&self) -> Option<u32> {
        fs::read_to_string(self.0.join("flashing")).ok().map(|n| n.parse().unwrap())
    }
    fn set_flashing(&self, value: Option<u32>) -> Result<(), String> {
        if self.has("locked") {
            return Err("locked".into());
        }
        let file = self.0.join("flashing");
        match value {
            Some(n) => fs::write(file, n.to_string()),
            None => fs::remove_file(file),
        }
        .map_err(|e| e.to_string())
    }
    fn room(&self, window: isize) -> Option<Box<dyn Strip>> {
        let file = self.0.join(format!("room {window}"));
        self.present().then(|| Box::new(Strip48(StandIn(self.0.clone()), file, RECT::default())) as _)
    }
    fn claim(&self) -> Option<Claim> {
        // Each case has a taskbar of its own.
        Claim::new(&format!("Reshell.{}", self.0.display()).replace('\\', "/"))
    }
}
