//! Clicks go through a skin: the person has chosen on its page that the mouse acts on what is below its panels, as if they were
//! painted on the screen.
//!
//! - It is kept in `settings.toml`, by the file of the skin. A skin can only say it about a panel of its own (`mouse = false`).
//! - The way back is never through the panel: the page of the skin has the switch, and the icon beside the clock leads there.
//! - What cannot be used then is said on that page. A bar that hides itself and an ordinary window stay as they are, or nobody could
//!   call the one back or close the other. `through.rs` of `reshell-skin` decides that from the file alone.
//! - Windows itself passes the mouse on. We see nothing of it, so no state such as `hover` comes on.
use crate::app::App;
use crate::desk::Desk;
use std::path::Path;

impl Desk {
    /// Whether the mouse goes through all of its panels that can have that.
    pub fn goes_through(&self) -> bool {
        self.through && !self.own
    }
}

impl App {
    pub fn goes_through(&self, file: &Path) -> bool {
        self.through.iter().any(|f| f == file)
    }

    /// The person's decision, for this skin.
    pub fn choose_through(&mut self, file: &Path, on: bool) -> Result<(), String> {
        if on == self.goes_through(file) {
            return Ok(());
        }
        let mut new = self.through.clone();
        new.retain(|f| f != file);
        new.extend(on.then(|| file.into()));
        let mut settings = self.takeover.settings()?;
        settings.click_through = new.clone();
        self.takeover.write(&settings)?;
        self.through = new;
        for d in self.desks_mut().filter(|d| !d.own && d.file == file) {
            d.through = on;
            // Its panels get other windows. They do not open anew, but are simply there.
            d.hold = Default::default();
            (d.session.hover, d.session.pressed, d.session.dragged) = (None, None, None);
            if d.shown {
                (d.starting, d.changed) = (true, true);
            }
        }
        self.news_for_panel = true;
        Ok(())
    }
}
