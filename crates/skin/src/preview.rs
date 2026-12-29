//! Looking into a file without opening it: a part with `type = "preview"` in a panel with `of = "item"`.
//!
//! Invariants:
//! - What is in the file never comes here. A skin says where it is to be seen, and the program shows it there.
//! - It is only in panels on top of all windows, because the program lays a window of its own over the part.
use crate::check::parts_of;
use crate::chord::Chord;
use crate::places::panel_of;
use crate::read::Seen;
use crate::reader::Reader;
use crate::scene::{Scene, answers};
use crate::session::{Session, entry_ids};
use crate::skin::{Kind, Layer, On, Skin, Trigger};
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
    let deaf = "on.space and on.key need keys = true in the panel, or it never gets a key";
    let listens =
        |on: &On| on.get(Trigger::Space).is_some() || on.at.iter().any(|a| matches!(a.0, Trigger::Key(_)));
    for (p, at) in seen.panels.iter().enumerate() {
        if listens(&skin.panels[p].on) && !hears(&p) {
            rd.report(*at, deaf);
        }
    }
    for (i, at) in seen.parts.iter().enumerate().filter(|p| listens(&skin.parts[p.0].on)) {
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

/// What these keys do at the part with this key, or in what is around it: the key of that, for `App::fire`.
pub fn key_at(skin: &Skin, scene: &Scene, key: &str, chord: Chord) -> Option<String> {
    answers(skin, scene, key, Trigger::Key(chord)).map(|a| a.0)
}

impl Session {
    /// The entry that was chosen last in this panel, if it still is.
    pub fn chosen_in(&self, panel: &str) -> Option<&str> {
        let its = |k: &&String| panel_of(k) == panel;
        let last = self.last_chosen.as_ref().filter(|k| self.chosen.contains(*k));
        last.filter(its).or_else(|| self.chosen.iter().find(its)).map(String::as_str)
    }

    /// The panel with the list that this one got its file from.
    pub fn came_from(&self, panel: &str) -> Option<&str> {
        self.about.get(panel).map(|a| &a.panel[..])
    }

    /// The file after the one that this panel is about, or before it, in the list that it came from. When that one alone was
    /// chosen there, or the keyboard was at it, the next one is instead. Gives its key, to bring it into sight. At the ends
    /// it stays. `shown` are the numbers in the order in which the list shows them, which can be less than all when it only
    /// shows what fits some letters. Without any the source says the order.
    pub fn next_about(&mut self, skin: &Skin, panel: &str, back: bool, shown: &[u64]) -> Option<String> {
        if !skin.panel(panel).is_some_and(|p| skin.panels[p].about) {
            return None;
        }
        let a = self.about.get(panel)?;
        let all = self.fed_of(&a.panel).get(&a.feed).filter(|s| s.place == a.place)?.clone();
        let place = |id: u64| all.files.iter().position(|f| f.id == id);
        let at = place(a.file.as_ref()?.id)?;
        let mut order: Vec<usize> = shown.iter().filter_map(|id| place(*id)).collect();
        if order.is_empty() {
            order = (0..all.files.len()).collect();
        }
        let now = order.iter().position(|i| *i == at)?;
        let to = *order.get(if back { now.checked_sub(1)? } else { now + 1 })?;
        let (mut entry, file) = (all.list.get(to)?.clone(), all.files.get(to)?.clone());
        let ids = entry_ids(&all.list);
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
        let mut on = None;
        for at in [&mut self.was_at, &mut self.at] {
            if let Some(k) = at.as_ref().and_then(moved) {
                on = Some(k.clone());
                *at = Some(k);
            }
        }
        let mut its = self.chosen.iter().filter(|k| panel_of(k) == from);
        let alone = its.next().filter(|_| its.next().is_none()).cloned();
        let Some((was, is)) = alone.and_then(|k| Some((moved(&k)?, k))).map(|(is, was)| (was, is)) else {
            return on;
        };
        self.chosen.remove(&was);
        self.chosen.insert(is.clone());
        (self.last_chosen, self.cursor) = (Some(is.clone()), Some(is.clone()));
        Some(is)
    }
}
