//! How large the person wants to see skins: one zoom for all of them, and one for a single skin that counts in place of it.
//!
//! - It belongs to the person and not to the skin. It is kept in `settings.toml`, by the file of the skin.
//! - It multiplies with the scale of the screen. A desk sees its screens through [`Screen::zoomed`], so its pixels are larger and
//!   there are fewer of them. Nothing is stretched, so everything stays sharp, and everything that goes by the scale is right.
//! - What several skins have in common is in pixels of the screen, not of a skin: the bars at an edge (`edges.rs`), the places
//!   that were made by hand (`kept.rs`), the grid, and messages.
//! - The windows of Reshell itself do not go by it. So the way back can always be read.
use crate::app::App;
use crate::screens::Screen;
use std::path::{Path, PathBuf};

/// In percent. With less nothing can be read, and with more nothing fits on a screen.
pub const LEAST: u16 = 50;
pub const MOST: u16 = 300;
const USUAL: u16 = 100;
/// What the buttons go through. A file can have any number between the two ends.
const STEPS: [u16; 14] = [50, 60, 70, 80, 90, 100, 110, 125, 150, 175, 200, 225, 250, 300];

/// A zoom that makes sense.
pub fn valid(percent: i64) -> Option<u16> {
    u16::try_from(percent).ok().filter(|p| (LEAST..=MOST).contains(p))
}

/// The next step up or down. At the end there is none.
pub fn step(now: u16, up: bool) -> Option<u16> {
    if up { STEPS.into_iter().find(|s| *s > now) } else { STEPS.into_iter().rev().find(|s| *s < now) }
}

/// All that the person has said about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Zooms {
    /// For every skin that has none of its own. `None`: as large as the skins are.
    pub all: Option<u16>,
    pub skins: Vec<(PathBuf, u16)>,
}

impl Zooms {
    /// The one that was chosen for this skin alone.
    pub fn own(&self, file: &Path) -> Option<u16> {
        self.skins.iter().find(|s| s.0 == file).map(|s| s.1)
    }
    pub fn for_all(&self) -> u16 {
        self.all.unwrap_or(USUAL)
    }
    /// The one that counts for this skin.
    pub fn of(&self, file: &Path) -> u16 {
        self.own(file).unwrap_or(self.for_all())
    }
    pub fn factor(&self, file: &Path) -> f32 {
        self.of(file) as f32 / 100.0
    }
    fn set_own(&mut self, file: &Path, percent: Option<u16>) {
        self.skins.retain(|s| s.0 != file);
        self.skins.extend(percent.map(|p| (file.into(), p)));
    }
    fn set_all(&mut self, percent: u16) {
        self.all = (percent != USUAL).then_some(percent);
    }
}

impl App {
    /// This screen as the skin at hand has it.
    pub fn its_screen(&self, id: isize) -> Option<Screen> {
        self.screens.iter().find(|s| s.id == id).map(|s| s.zoomed(self.desk.zoom))
    }
    /// The same for the screen with this place of the desktop.
    pub fn its_screen_at(&self, x: i32, y: i32) -> Option<Screen> {
        self.screens.iter().find(|s| s.holds(x, y)).map(|s| s.zoomed(self.desk.zoom))
    }

    /// The person wants to see this skin as large as that, or without a number as large as all others.
    pub fn choose_zoom(&mut self, file: &Path, percent: Option<u16>) -> Result<(), String> {
        let mut new = self.zooms.clone();
        new.set_own(file, percent);
        self.take_zooms(new)
    }

    /// The same for all that have no zoom of their own.
    pub fn choose_zoom_for_all(&mut self, percent: u16) -> Result<(), String> {
        let mut new = self.zooms.clone();
        new.set_all(percent);
        self.take_zooms(new)
    }

    /// A copy is as large as what it was made from.
    pub fn copy_zoom(&mut self, from: &Path, to: &Path) -> Result<(), String> {
        self.choose_zoom(to, self.zooms.own(from))
    }

    /// First on the disk. What cannot be kept is not shown either.
    fn take_zooms(&mut self, new: Zooms) -> Result<(), String> {
        if new == self.zooms {
            return Ok(());
        }
        let mut settings = self.takeover.settings()?;
        settings.zooms = new.clone();
        self.takeover.write(&settings)?;
        self.zooms = new;
        self.follow_zoom();
        self.news_for_panel = true;
        Ok(())
    }

    /// Each skin that is to be of another size now is drawn anew. Its panels stay where they are on the screen.
    fn follow_zoom(&mut self) {
        let zooms = self.zooms.clone();
        for d in self.desks_mut().filter(|d| !d.own) {
            let to = zooms.factor(&d.file);
            let by = d.zoom / to;
            if std::mem::replace(&mut d.zoom, to) == to {
                continue;
            }
            // Free places and the sizes of windows are in pixels of the skin.
            let s = &mut d.session;
            let one = |p: &mut (f32, f32)| *p = (p.0 * by, p.1 * by);
            s.spots.values_mut().chain(s.sizes.values_mut()).for_each(one);
            s.home.values_mut().for_each(|h| one(&mut h.1));
            d.snapped.values_mut().for_each(|(spot, size)| [spot, size].into_iter().for_each(one));
            one(&mut s.mouse);
            // The bars are pushed and joined anew. Nothing glides there: it is simply as large as that.
            (s.stands, s.joins) = Default::default();
            (s.hover, s.pressed, s.dragged) = (None, None, None);
            d.hold = Default::default();
            (d.measured, d.untold) = (false, true);
            if d.shown {
                (d.repaint, d.starting, d.changed) = (true, true, true);
            }
        }
        self.tiling.due = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_zoom_of_a_skin_counts_before_the_one_for_all() {
        let (a, b) = (Path::new("a/skin.toml"), Path::new("b/skin.toml"));
        let mut z = Zooms::default();
        assert_eq!((z.of(a), z.factor(a), z.own(a)), (100, 1.0, None));
        z.set_all(150);
        z.set_own(a, Some(100));
        assert_eq!((z.of(a), z.of(b), z.for_all()), (100, 150, 150));
        z.set_own(a, Some(75));
        assert_eq!((z.factor(a), z.skins.len()), (0.75, 1));
        // Without one of its own it goes with the others again, and the usual size is no choice at all.
        z.set_own(a, None);
        assert_eq!(z.of(a), 150);
        z.set_all(100);
        assert_eq!(z, Zooms::default());
    }

    #[test]
    fn the_steps_go_from_one_end_to_the_other() {
        let all = |from, up| std::iter::successors(Some(from), |n| step(*n, up)).collect::<Vec<u16>>();
        assert_eq!(all(LEAST, true), STEPS);
        assert_eq!(all(MOST, false), STEPS.into_iter().rev().collect::<Vec<_>>());
        // From a number that somebody has written into the file.
        assert_eq!((step(133, true), step(133, false)), (Some(150), Some(125)));
    }

    #[test]
    fn a_zoom_has_its_bounds() {
        assert_eq!(
            [49, 50, 300, 301, -100, 1 << 40].map(valid),
            [None, Some(50), Some(300), None, None, None]
        );
    }

    #[test]
    fn a_zoomed_screen_has_fewer_and_larger_pixels() {
        use windows::Win32::Foundation::RECT;
        let r = RECT { left: 100, top: 0, right: 2020, bottom: 1080 };
        let s = Screen { id: 1, name: 1, full: r, work: r, scale: 1.25, primary: true };
        let z = s.zoomed(2.0);
        assert_eq!((s.area(), z.area()), ((1536.0, 864.0), (768.0, 432.0)));
        // The same place of the desktop, and back again.
        assert_eq!(z.to_scene(600, 500), (200.0, 200.0));
        assert_eq!(z.to_desktop(z.to_scene(600, 500)), (600, 500));
        assert_eq!(s.zoomed(1.0), s);
    }
}
