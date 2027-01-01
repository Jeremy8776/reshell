//! What happens when the person goes to another window.
use crate::app::App;
use crate::apps;
use windows::core::Result;

impl App {
    /// Another window came to the front. Panels that close on a click beside them close, unless it is one of ours.
    pub fn other_in_front(&mut self) -> Result<()> {
        self.focus();
        if !apps::ours_in_front() {
            self.at_skins(|a| {
                a.outside(None, &[]);
                Ok(())
            })?;
            self.leave_menu(|a| a.outside(None, &[]))?;
            self.clicked_beside_choice(true);
        }
        self.gather();
        if self.reads.language {
            self.look_at_language();
        }
        Ok(())
    }

    pub fn focus(&mut self) {
        let now = apps::focused();
        self.news.follow(now);
        if now != self.active {
            // What came until now was in sight.
            self.see_program();
            self.active = now;
            self.handover_focus();
            self.attention_given();
            now.into_iter().for_each(|w| self.window_used(w));
            self.look_again(|n| n.apps);
            self.look_at_pins();
        }
    }
}
