//! Mistakes about windows and what is pinned to the bar, which only show when the whole file has been read: a live picture away
//! from any window, a panel that has no button to wait for, and what needs the leave of the person.
use crate::check::{all_in, parts_of, windows};
use crate::props::Place;
use crate::read::Seen;
use crate::reader::Reader;
use crate::skin::*;
use crate::value::Name;
use std::collections::BTreeSet;

/// The parts in the entries of a list of windows.
fn in_lists(skin: &Skin) -> BTreeSet<usize> {
    let entries = skin.parts.iter().filter_map(|p| match &p.kind {
        Kind::List { of: Source::Apps { .. }, each, .. } => Some(*each),
        _ => None,
    });
    all_in(skin, entries.collect())
}

/// The panels with `of = "item"` that can be about a window: those that open from the entry of such a list, and from there.
fn about_windows(skin: &Skin, entries: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut out: BTreeSet<usize> = (0..skin.panels.len()).filter(|p| skin.panels[*p].peek).collect();
    let mut from = entries.clone();
    loop {
        let before = out.len();
        for a in from.iter().flat_map(|p| skin.parts[*p].on.all()) {
            if let Action::Panel(_, p) = a
                && skin.panels[*p].about
            {
                out.insert(*p);
            }
        }
        if out.len() == before {
            return out;
        }
        from = out.iter().flat_map(|p| parts_of(skin, *p)).collect();
    }
}

pub fn check(rd: &Reader, src: &str, skin: &Skin, seen: &Seen) {
    let entries = in_lists(skin);
    let panels = about_windows(skin, &entries);
    let mut shown = entries.clone();
    panels.iter().for_each(|p| shown.extend(parts_of(skin, *p)));
    for (i, at) in seen.parts.iter().enumerate() {
        if skin.parts[i].kind == Kind::Window && !shown.contains(&i) {
            rd.report(
                *at,
                "type = \"window\" only works in a list of \"apps\", or in a panel with of = \"item\" that opens from one",
            );
        }
    }
    for (p, at) in skin.panels.iter().zip(&seen.panels).filter(|p| p.0.peek) {
        let button = |n: &String| entries.iter().any(|i| skin.parts[*i].name == *n);
        let good = matches!(&p.base.place, Some(Place::Beside { part: Some(n), .. }) if button(n));
        if !p.about {
            rd.report(*at, "peek needs of = \"item\": it is about the window whose button the mouse is on");
        }
        if !good {
            rd.report(
                *at,
                "peek needs a place beside the entries of a list of \"apps\", such as \"beside dock.app\"",
            );
        }
        if p.open {
            rd.report(*at, "a panel with peek = true opens by itself, so leave out open");
        }
    }
    if !windows(skin) {
        return;
    }
    let own =
        skin.parts.iter().any(|p| matches!(p.kind, Kind::List { of: Source::My(_) | Source::Data(_), .. }));
    let counts = skin.names().into_iter().any(|n| matches!(n, Name::Item(f) if f == "notices"));
    if counts && !own && !skin.asks.notifications {
        let how = "needs permission: add notifications = true under [permissions]";
        rd.report(src.find("item.notices").unwrap_or(0), format!("\"item.notices\" {how}"));
    }
    let pins = |p: &Part| matches!(p.kind, Kind::List { of: Source::Apps { pinned: true, .. }, .. });
    let starts = |a: &Action| matches!(a, Action::SwitchItem | Action::ShowItem);
    if skin.parts.iter().any(pins)
        && !skin.asks.launch
        && let Some((at, _)) = seen.actions.borrow().iter().find(|a| starts(&a.1))
    {
        let how = "starts a pinned program that is not open, and that needs permission: add launch = true under [permissions]";
        rd.report(*at, format!("in a list of \"apps.pinned\" a click {how}"));
    }
}
