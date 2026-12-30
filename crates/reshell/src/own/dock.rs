//! Where the panel that is worked on stands beside the skin editor. Only the arithmetic: `room.rs` moves things.
//!
//! All in pixels of the skin, on the usable part of one screen. The two never cover each other, and the panel is never above
//! or below the editor.
use reshell_skin::{Rect, rect};

/// Between the two.
pub const GAP: f32 = 8.0;
/// Around the panel, when it stands inside an editor that fills the screen.
pub const PAD: f32 = 12.0;
/// Between the settings and that room. `editor.toml` has it as well.
const SPLIT: f32 = 10.0;
/// The editor gets no narrower for it. The person cannot pull it that far, but its settings can still be used, and with less
/// than this a panel of 640 would not fit beside it on a laptop.
pub const NARROW: f32 = 600.0;
/// And no wider, or a value is far away from its name on a large screen. What is left belongs to the panel.
pub const SETTINGS: f32 = 720.0;
/// So far it slides out, and back in.
pub const SLIDE: f32 = 48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Right,
    Left,
}

impl Side {
    /// How far along it is while it is closed: towards the editor.
    pub fn tuck(self) -> f32 {
        match self {
            Side::Right => -SLIDE,
            Side::Left => SLIDE,
        }
    }
}

/// Which side of the editor it comes out at, and where the editor goes for that. `last`: the side it is at already, which it
/// only leaves when there is no room. `None`: it is too wide for this screen.
pub fn dock(editor: Rect, panel: (f32, f32), area: (f32, f32), last: Option<Side>) -> Option<(Rect, Side)> {
    let need = panel.0 + GAP;
    let fits = |s: &Side| match s {
        Side::Right => editor.right() + need <= area.0,
        Side::Left => editor.x >= need,
    };
    let order = if last == Some(Side::Left) { [Side::Left, Side::Right] } else { [Side::Right, Side::Left] };
    if let Some(side) = order.into_iter().find(fits) {
        return Some((editor, side));
    }
    let wide = editor.w.min(area.0 - need);
    if wide < NARROW {
        return None;
    }
    // Sideways, and to the side that is nearer.
    let right = editor.x.min(area.0 - need - wide);
    let left = editor.x.max(need).min(area.0 - wide);
    let (x, side) = if (right - editor.x).abs() <= (left - editor.x).abs() {
        (right, Side::Right)
    } else {
        (left, Side::Left)
    };
    Some((rect(x, editor.y, wide, editor.h), side))
}

/// Where the panel is then: level with the top of the editor, or higher when it would not fit on the screen.
pub fn beside(editor: Rect, side: Side, panel: (f32, f32), area: (f32, f32)) -> (f32, f32) {
    let x = match side {
        Side::Right => editor.right() + GAP,
        Side::Left => editor.x - GAP - panel.0,
    };
    (x, editor.y.min(area.1 - panel.1).max(0.0))
}

/// How wide the room for it is in an editor that fills the screen. `split`: what it shares with the settings, which get
/// no more than they need. `None`: it is too wide.
pub fn well(panel: (f32, f32), area: (f32, f32), split: f32) -> Option<f32> {
    let wide = panel.0 + 2.0 * PAD;
    (area.0 - wide - SPLIT >= NARROW).then(|| wide.max(split - SPLIT - SETTINGS))
}

/// Where the panel is in that room: in the middle.
pub fn inside(well: Rect, panel: (f32, f32), area: (f32, f32)) -> (f32, f32) {
    let x = well.x + ((well.w - panel.0) / 2.0).max(PAD);
    let y = well.y + ((well.h - panel.1) / 2.0).max(PAD);
    (x.round(), y.min(area.1 - panel.1 - PAD).max(0.0).round())
}

/// How wide the settings are when they have the editor for themselves. 0: as wide as there is room.
pub fn alone(split: f32) -> f32 {
    if split > SETTINGS { SETTINGS } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2560 by 1440 at 100, 125 and 150 percent, 1920 by 1080 at 100 and 150, and two laptops.
    const AREAS: [(f32, f32); 7] = [
        (2560.0, 1400.0),
        (2048.0, 1112.0),
        (1707.0, 920.0),
        (1920.0, 1040.0),
        (1280.0, 680.0),
        (1366.0, 728.0),
        (1440.0, 860.0),
    ];
    /// Of the launcher, the controls and the start menu.
    const PANELS: [(f32, f32); 3] = [(560.0, 460.0), (640.0, 460.0), (600.0, 620.0)];

    fn editor(x: f32, y: f32, area: (f32, f32)) -> Rect {
        let (w, h) = (1240.0f32.min(area.0), 820.0f32.min(area.1));
        rect(x.min(area.0 - w), y.min(area.1 - h), w, h)
    }

    #[test]
    fn it_is_at_the_side_and_covers_nothing() {
        for area in AREAS {
            for panel in PANELS {
                for (x, y) in [(0.0, 0.0), (100.0, 90.0), (660.0, 290.0), (9e3, 9e3)] {
                    for last in [None, Some(Side::Left), Some(Side::Right)] {
                        let from = editor(x, y, area);
                        let (to, side) = dock(from, panel, area, last).unwrap();
                        let at = beside(to, side, panel, area);
                        let p = rect(at.0, at.1, panel.0, panel.1);
                        assert!(p.x >= to.right() || p.right() <= to.x, "{area:?} {panel:?}: {to:?} {p:?}");
                        for r in [to, p] {
                            assert!(r.x >= 0.0 && r.right() <= area.0 + 0.1, "{area:?} {panel:?}: {r:?}");
                            assert!(r.y >= 0.0 && r.bottom() <= area.1 + 0.1, "{area:?} {panel:?}: {r:?}");
                        }
                        assert!((to.y, to.h) == (from.y, from.h) && to.w >= NARROW);
                        assert!(p.y == to.y || p.bottom() == area.1, "level with its top");
                    }
                }
            }
        }
    }

    #[test]
    fn the_editor_changes_as_little_as_it_can() {
        let (big, hd, launcher) = ((2560.0, 1400.0), (1920.0, 1040.0), PANELS[0]);
        let at = |x| rect(x, 100.0, 1240.0, 820.0);
        // In the middle of a large screen it has room as it is, and so it has at its left end.
        assert_eq!(dock(at(660.0), launcher, big, None), Some((at(660.0), Side::Right)));
        assert_eq!(dock(at(0.0), launcher, hd, None), Some((at(0.0), Side::Right)));
        // Only the left has room.
        assert_eq!(dock(at(1300.0), launcher, big, None), Some((at(1300.0), Side::Left)));
        // Both have. It stays where it is.
        assert_eq!(dock(at(600.0), launcher, big, Some(Side::Left)), Some((at(600.0), Side::Left)));
        // Neither has. The editor goes to the nearer side, as far as it takes.
        assert_eq!(dock(at(340.0), launcher, hd, None), Some((at(112.0), Side::Right)));
        assert_eq!(dock(at(500.0), launcher, hd, None), Some((at(568.0), Side::Left)));
        // Narrower only when there is no other way.
        let (to, _) = dock(at(0.0), (900.0, 500.0), hd, None).unwrap();
        assert_eq!(to, rect(0.0, 100.0, 1920.0 - 900.0 - GAP, 820.0));
        assert_eq!(dock(at(0.0), (1400.0, 900.0), hd, None), None, "too wide for both");
    }

    #[test]
    fn inside_an_editor_that_fills_the_screen() {
        for area in AREAS {
            for panel in PANELS {
                // Beside the list on the left.
                let split = area.0 - 248.0 - 38.0;
                let wide = well(panel, area, split).unwrap();
                let room = rect(area.0 - 14.0 - wide, 66.0, wide, area.1 - 80.0);
                let at = inside(room, panel, area);
                let p = rect(at.0, at.1, panel.0, panel.1);
                assert!(p.x >= room.x && p.right() <= room.right(), "{area:?} {panel:?}");
                assert!(p.y >= 40.0 && p.bottom() <= area.1, "{area:?} {panel:?}: {p:?}");
                assert!(area.0 - wide >= NARROW, "the settings keep enough");
                assert!(split - SPLIT - wide <= SETTINGS, "and get no more than they need");
                assert!(((p.x - room.x) - (room.right() - p.right())).abs() <= 1.0, "in the middle");
            }
        }
        assert_eq!(well((1400.0, 900.0), (1920.0, 1040.0), 1634.0), None);
        // On a small screen the panel has what it needs, and on a large one the rest.
        assert_eq!(well(PANELS[0], (1366.0, 728.0), 1080.0), Some(584.0));
        assert_eq!(well(PANELS[0], (2560.0, 1400.0), 2274.0), Some(2274.0 - SPLIT - SETTINGS));
    }

    #[test]
    fn settings_without_a_panel_beside_them() {
        assert_eq!((alone(2274.0), alone(600.0), alone(0.0)), (SETTINGS, 0.0, 0.0));
    }
}
