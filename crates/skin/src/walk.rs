//! Going through a list with `choose = "click"` by key, as in Explorer: the arrows choose the next file, with Shift all on the
//! way, letters go to a name that begins with them, and all can be chosen at once.
use crate::choose::MOST;
use crate::entry::FileMark;
use crate::places::panel_of;
use crate::session::part_of;
use crate::skin::{Choosing, Kind, Source};
use crate::value::Val;
use crate::{Session, Skin};
use smooth_shapes::Rect;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stride {
    Left,
    Right,
    Up,
    Down,
    First,
    Last,
    PageUp,
    PageDown,
}

/// What `"choose …"` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    All,
    None,
    /// Those that are not chosen now.
    Others,
}

/// Two in a row stand at the same height, but for what rounding does.
const LEVEL: f32 = 1.0;

/// Where a key leads from the entry `at`, by where they all lie. `page`: how much of them can be seen at once. Without a
/// place it begins at an end.
pub fn stride(all: &[Rect], at: Option<usize>, to: Stride, page: f32) -> Option<usize> {
    use Stride::*;
    let last = all.len().checked_sub(1)?;
    let Some((i, now)) = at.and_then(|i| Some((i, all.get(i)?))) else {
        return Some(if matches!(to, Last | Up | PageUp) { last } else { 0 });
    };
    let far = (page - now.h).max(now.h);
    // The nearest row in that direction, or the furthest one on the page, and in it what stands nearest.
    let row = |down: bool, page: bool| {
        let by = |r: &Rect| if down { r.y - now.y } else { now.y - r.y };
        let mut rows: Vec<f32> = all.iter().map(by).filter(|d| *d > LEVEL).collect();
        rows.sort_by(f32::total_cmp);
        let on_page = rows.iter().copied().take_while(|d| *d <= far).last();
        let want = on_page.filter(|_| page).or(rows.first().copied())?;
        let side = |r: &Rect| (r.cx() - now.cx()).abs();
        let its = all.iter().enumerate().filter(|(_, r)| (by(r) - want).abs() <= LEVEL);
        its.min_by(|a, b| side(a.1).total_cmp(&side(b.1))).map(|n| n.0)
    };
    Some(match to {
        Left => i.saturating_sub(1),
        Right => (i + 1).min(last),
        First => 0,
        Last => last,
        Up => row(false, false).unwrap_or(i),
        Down => row(true, false).unwrap_or(i),
        PageUp => row(false, true).unwrap_or(i),
        PageDown => row(true, true).unwrap_or(i),
    })
}

impl Skin {
    /// Whether the entries of this part are chosen with a click, and the arrows go from one to the next.
    pub fn walks(&self, part: usize) -> bool {
        matches!(&self.parts[part].kind, Kind::List { choose: Choosing::Click, of: Source::Data(_), .. })
    }
}

/// The source of the list with this key, and the name of the part that it repeats.
fn fed_by<'a>(skin: &'a Skin, list: &str) -> Option<(&'a str, &'a str)> {
    let name = part_of(list.rsplit('/').next().unwrap_or(list));
    match &skin.parts.iter().find(|p| p.name == name)?.kind {
        Kind::List { of: Source::Data(feed), each, .. } => Some((feed, &skin.parts[*each].name)),
        _ => None,
    }
}

impl Session {
    /// The keys of all entries that a list shows, or would with more room, in the order in which it shows them. `list` is the
    /// key of the list itself. With the names of the entries.
    pub fn shown_in(&self, skin: &Skin, list: &str) -> Vec<(String, String)> {
        let name = part_of(list.rsplit('/').next().unwrap_or(list));
        let Some(Kind::List { of: Source::Data(feed), each, find, .. }) =
            skin.parts.iter().find(|p| p.name == name).map(|p| &p.kind)
        else {
            return vec![];
        };
        let each = &skin.parts[*each].name;
        let Some(a) = self.fed_of(panel_of(list)).get(feed) else { return vec![] };
        let typed = find.as_ref().and_then(|f| self.my.get(f)).map(Val::show).unwrap_or_default();
        let one = |i: usize| {
            let name = a.list.get(i)?.get("name").map(Val::show).unwrap_or_default();
            Some((format!("{list}/{each}:{}", a.ids().get(i)?), name))
        };
        match a.found(&typed) {
            Some(fit) => fit.iter().filter_map(|i| one(*i)).collect(),
            None => (0..a.list.len()).filter_map(one).collect(),
        }
    }

    /// `"choose all"` and the like, in the list with this key.
    pub fn choose_many(&mut self, skin: &Skin, list: &str, what: Pick) {
        let name = part_of(list.rsplit('/').next().unwrap_or(list));
        let kind = skin.parts.iter().find(|p| p.name == name).map(|p| &p.kind);
        if !matches!(kind, Some(Kind::List { choose, .. }) if *choose != Choosing::No) {
            return;
        }
        let all = self.shown_in(skin, list);
        let its = format!("{list}/");
        let had: BTreeSet<String> = self.chosen.iter().filter(|k| k.starts_with(&its)).cloned().collect();
        self.chosen.retain(|k| !k.starts_with(&its));
        let new = all.into_iter().map(|e| e.0).filter(|k| match what {
            Pick::All => true,
            Pick::None => false,
            Pick::Others => !had.contains(k),
        });
        self.chosen.extend(new.take(MOST));
    }

    /// The entry in this panel that the keys go on from: the last one that was chosen, if it still is.
    pub fn cursor_in(&self, panel: &str) -> Option<&str> {
        let its = |k: &&String| panel_of(k) == panel && self.chosen.contains(*k);
        self.cursor.as_ref().filter(its).map(String::as_str).or_else(|| self.chosen_in(panel))
    }

    /// The entry after the one at hand whose name begins with these letters. With one letter it goes round through all of them,
    /// with more it stays where it is as long as that fits.
    pub fn begins_with(&self, skin: &Skin, list: &str, typed: &str) -> Option<String> {
        let all = self.shown_in(skin, list);
        let at = self.cursor_in(panel_of(list)).and_then(|c| all.iter().position(|e| e.0 == c));
        let one = typed.chars().count() == 1;
        let from = at.map_or(0, |i| if one { i + 1 } else { i });
        let low = typed.to_lowercase();
        let fits = |e: &&(String, String)| e.1.to_lowercase().starts_with(&low);
        all.iter().skip(from).chain(all.iter().take(from)).find(fits).map(|e| e.0.clone())
    }

    /// The entry that was chosen last, wherever it is.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    pub fn is_chosen(&self, entry: &str) -> bool {
        self.chosen.contains(entry)
    }

    /// Whether this list shows the very folder that its panel is in. On the way there it still shows the one from before.
    pub fn shows_its_folder(&self, skin: &Skin, list: &str) -> bool {
        let Some((feed, _)) = fed_by(skin, list).filter(|f| !f.0.contains('/')) else { return false };
        let panel = panel_of(list);
        self.fed_of(panel).get(feed).is_some_and(|a| a.place == self.place(panel, feed))
    }

    /// The entries of the list with this key whose files are meant.
    pub fn entries_with(&self, skin: &Skin, list: &str, meant: impl Fn(&FileMark) -> bool) -> Vec<String> {
        let Some((feed, each)) = fed_by(skin, list) else { return vec![] };
        let Some(a) = self.fed_of(panel_of(list)).get(feed) else { return vec![] };
        let both = a.ids().iter().zip(&a.files);
        both.filter(|b| meant(b.1)).map(|b| format!("{list}/{each}:{}", b.0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::rect;

    #[test]
    fn arrows_go_through_a_grid() {
        // Three in a row: 0 1 2 / 3 4 5 / 6 7
        let all: Vec<Rect> =
            (0..8).map(|i| rect((i % 3) as f32 * 10.0, (i / 3) as f32 * 10.0, 10.0, 10.0)).collect();
        let to = |at: usize, s| stride(&all, Some(at), s, 20.0).unwrap();
        use Stride::*;
        assert_eq!([to(1, Down), to(4, Up), to(1, Right), to(0, Left), to(7, Right)], [4, 1, 2, 0, 7]);
        assert_eq!(
            [to(5, Down), to(7, Down), to(1, Up)],
            [7, 7, 1],
            "the last row is shorter, and ends stay"
        );
        assert_eq!([to(1, First), to(1, Last), to(1, PageDown), to(7, PageUp)], [0, 7, 4, 4]);
        assert_eq!(stride(&all, Some(0), PageDown, 30.0), Some(6));
        assert_eq!([stride(&all, None, Down, 9.0), stride(&all, None, Up, 9.0)], [Some(0), Some(7)]);
        assert_eq!(stride(&[], None, Down, 9.0), None);
    }
}
