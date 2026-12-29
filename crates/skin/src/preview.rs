//! Looking into a file without opening it: a part with `type = "preview"` in a panel with `of = "item"`.
//!
//! Invariants:
//! - What is in the file never comes here. A skin says where it is to be seen, and the program shows it there.
//! - It is only in panels on top of all windows, because the program lays a window of its own over the part.
use crate::check::parts_of;
use crate::places::panel_of;
use crate::read::Seen;
use crate::reader::Reader;
use crate::scene::{Scene, answers};
use crate::session::{Session, entry_ids};
use crate::skin::{Kind, Layer, Skin, Trigger};
use crate::value::Val;

/// Whether files are looked into in this panel.
pub fn previews(skin: &Skin, panel: usize) -> bool {
    parts_of(skin, panel).into_iter().any(|i| skin.parts[i].kind == Kind::Preview)
}

pub(crate) fn check(rd: &Reader, skin: &Skin, seen: &Seen) {
    for (p, at) in seen.panels.iter().enumerate().filter(|p| previews(skin, p.0)) {
        let panel = &skin.panels[p];
        if !panel.about {
            let what = "type = \"preview\" only works in a panel with of = \"item\"";
            rd.report(*at, format!("{what}, so [panel.{}] needs that", panel.name));
        } else if panel.layer != Layer::Top {
            rd.report(*at, format!("a preview needs layer = \"top\" in [panel.{}]", panel.name));
        }
    }
    let hears = |p: &usize| skin.panels[*p].keys;
    let deaf = "on.space needs keys = true in the panel, or it never gets a key";
    for (p, at) in seen.panels.iter().enumerate() {
        if skin.panels[p].on.get(Trigger::Space).is_some() && !hears(&p) {
            rd.report(*at, deaf);
        }
    }
    for (i, at) in seen.parts.iter().enumerate().filter(|p| skin.parts[p.0].on.get(Trigger::Space).is_some())
    {
        let mut around = (0..skin.panels.len()).filter(|p| parts_of(skin, *p).contains(&i)).peekable();
        if around.peek().is_some() && !around.any(|p| hears(&p)) {
            rd.report(*at, deaf);
        }
    }
}

/// What the Space key is for at the part with this key. `None`: it does what a click does, as a button in there is nearer
/// than what the skin says about the key.
pub fn space_at(skin: &Skin, scene: &Scene, key: &str) -> Option<String> {
    let of = |t| answers(skin, scene, key, t).map(|a| a.0);
    let space = of(Trigger::Space)?;
    // Both are around the same part, so the longer key is the nearer one.
    of(Trigger::Click).is_none_or(|c| c.len() <= space.len()).then_some(space)
}

impl Session {
    /// The entry that was chosen last in this panel, if it still is.
    pub fn chosen_in(&self, panel: &str) -> Option<&str> {
        let its = |k: &&String| panel_of(k) == panel;
        let last = self.last_chosen.as_ref().filter(|k| self.chosen.contains(*k));
        last.filter(its).or_else(|| self.chosen.iter().find(its)).map(String::as_str)
    }

    /// The file after the one that this panel is about, or before it, in the list that it came from. When that one alone was
    /// chosen there, or the keyboard was at it, the next one is instead. Gives its key, to bring it into sight. At the ends
    /// it stays.
    pub fn next_about(&mut self, skin: &Skin, panel: &str, back: bool) -> Option<String> {
        if !skin.panel(panel).is_some_and(|p| skin.panels[p].about) {
            return None;
        }
        let a = self.about.get(panel)?;
        let shown = self.fed_of(&a.panel).get(&a.feed).filter(|s| s.place == a.place)?.clone();
        let at = shown.files.iter().position(|f| Some(f.id) == a.file.as_ref().map(|f| f.id))?;
        let to = if back { at.checked_sub(1)? } else { at + 1 };
        let (mut entry, file) = (shown.list.get(to)?.clone(), shown.files.get(to)?.clone());
        let ids = entry_ids(&shown.list);
        entry.insert("chosen".into(), Val::Num(1.0));
        let from = a.panel.clone();
        let a = self.about.get_mut(panel)?;
        a.name = entry.get("name").map(Val::show).unwrap_or_default();
        (a.entry, a.file, a.others) = (entry, Some(file), vec![]);
        let (old, new) = (format!(":{}", ids[at]), format!(":{}", ids[to]));
        let moved = |k: &String| {
            let list = Some(k).filter(|k| panel_of(k) == from)?.strip_suffix(&old)?;
            Some(format!("{list}{new}"))
        };
        let on = self.at.as_ref().and_then(moved);
        let mut its = self.chosen.iter().filter(|k| panel_of(k) == from);
        let alone = its.next().filter(|_| its.next().is_none()).cloned();
        if on.is_some() {
            self.at = on.clone();
        }
        let Some((was, is)) = alone.and_then(|k| Some((moved(&k)?, k))).map(|(is, was)| (was, is)) else {
            return on;
        };
        self.chosen.remove(&was);
        self.chosen.insert(is.clone());
        self.last_chosen = Some(is.clone());
        Some(is)
    }
}
