//! The open windows, as the skins see them: which there are, their names and their icons.
use crate::app::App;
use crate::apps::{self, Found};
use crate::events::Image;
use crate::programs::is_window;
use reshell_skin::App as Button;
use smooth_compose::Bitmap;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Programs often set their icon a moment after their window appears.
const ICON_SETTLES: Duration = Duration::from_secs(10);

/// An open window, and since when it has been there.
pub struct Known {
    pub window: Found,
    since: Instant,
}

impl App {
    pub fn look_at_windows(&mut self) {
        let found = apps::list(&self.screens);
        // While the desktop is lifted, a full-screen program lies below it.
        let covered = if self.desktop.lifted() { vec![] } else { apps::covered(&found) };
        for d in self.desks_mut() {
            let was = d.visible();
            d.views.iter_mut().for_each(|v| v.cover(covered.contains(&v.screen.id)));
            // It wants to know more now, or less.
            d.changed |= was != d.visible();
        }
        self.takeover.covers(&covered);
        self.covered = covered;
        let order: Vec<isize> = self.windows.iter().map(|w| w.window.id).collect();
        let found = apps::in_order(&order, found);
        if found.iter().eq(self.windows.iter().map(|w| &w.window)) {
            return;
        }
        let now = Instant::now();
        let since: HashMap<isize, Instant> = self.windows.iter().map(|w| (w.window.id, w.since)).collect();
        self.windows = found
            .into_iter()
            .map(|window| Known { since: since.get(&window.id).copied().unwrap_or(now), window })
            .collect();
        let new = self.windows.iter().map(|w| w.window.id).filter(|id| !since.contains_key(id));
        let new: Vec<isize> = new.collect();
        new.iter().for_each(|id| self.icons.ask(*id));
        self.handover_windows(&new);
        let windows = &self.windows;
        self.pictures.retain(|id, _| !is_window(*id) || windows.iter().any(|w| w.window.id as u64 == *id));
        self.name_buttons();
    }

    /// Tell the skins about the open windows.
    pub fn name_buttons(&mut self) {
        let button = |w: &Known| Button {
            id: w.window.id as u64,
            title: w.window.title.clone(),
            minimised: w.window.minimised,
            attention: self.attention.has(w.window.id),
            icon: self.pictures.get(&(w.window.id as u64)).map(|p| p.0),
            screen: w.window.screen,
        };
        self.buttons = self.windows.iter().map(button).collect();
        self.look_again(|n| n.apps);
    }

    pub fn renamed(&mut self, id: isize) {
        let Some(w) = self.windows.iter_mut().find(|w| w.window.id == id) else {
            // A window without a title gets no button. It may have one now.
            return self.gather();
        };
        let title = apps::title(apps::hwnd(id));
        if w.since.elapsed() < ICON_SETTLES {
            self.icons.ask(id);
        }
        if !title.is_empty() && title != w.window.title {
            w.window.title = title;
            self.name_buttons();
        }
    }

    pub fn icon(&mut self, window: isize, image: Option<Image>) {
        let Some(i) = image.filter(|_| self.windows.iter().any(|w| w.window.id == window)) else { return };
        let old = self.pictures.get(&(window as u64));
        if old.is_some_and(|(_, b)| b.bgra == i.bgra) {
            return;
        }
        let version = old.map_or(0, |o| o.0 + 1);
        self.pictures.insert(window as u64, (version, Bitmap::new(i.w, i.h, i.bgra)));
        self.name_buttons();
    }
}
