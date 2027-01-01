//! Events, tasks and notes in skins: which of them a source shows, what a skin may do with them, and the actions that keep
//! a new one, tick one off or remove one. Where they come from is not the business of a skin.
//!
//! Invariants:
//! - A skin sees only the kinds that its permissions name, and changes only those under `keep`, which are among them.
//! - Only the person adds, ticks off and removes, with a click or Enter, and at once. No timer and no script can.
//! - The same goes for reading everything again, so that no skin asks a calendar more often than the person wants.
//! - Only what Reshell keeps itself can be changed. An entry of a connected calendar is only read.
use crate::control::Asks;
use crate::effect::Effect;
use crate::feed::{Feed, ItemKind, Items, Origin};
use crate::reader::{Reader, Section, did_you_mean};
use crate::session::Session;
use crate::skin::{Action, Skin, Source};
use crate::time::LocalTime;
use crate::value::Val;
use reshell_items::{Day, Span};

/// Days before or after the one that is asked for: a year and a day.
const FARTHEST: f32 = 366.0;
/// Letters of a new task or note.
const LONGEST_LINE: usize = 1000;

fn many(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Event => "events",
        ItemKind::Task => "tasks",
        ItemKind::Note => "notes",
    }
}

/// Such as "events, tasks and notes".
fn all_of(kinds: &[ItemKind]) -> String {
    let names: Vec<&str> = kinds.iter().map(|k| many(*k)).collect();
    match names.split_last() {
        Some((last, before)) if !before.is_empty() => format!("{} and {last}", before.join(", ")),
        _ => names.concat(),
    }
}

/// In the order of the kinds, and each one once.
fn kinds(s: &Section, key: &'static str) -> Option<Vec<ItemKind>> {
    let written = s.texts(key)?;
    let mut out = vec![];
    for (n, at) in written {
        match ItemKind::parse(n) {
            Some(k) => out.push(k),
            None => {
                let hint = did_you_mean(n, ItemKind::ALL.iter().map(|k| k.0));
                s.rd.report(
                    at,
                    format!("{key} can have \"event\", \"task\" and \"note\", not \"{n}\"{hint}"),
                );
            }
        }
    }
    Some(ItemKind::ALL.iter().map(|k| k.1).filter(|k| out.contains(k)).collect())
}

/// `items` and `keep` under `[permissions]`.
pub fn permissions(s: &Section) -> (Vec<ItemKind>, Vec<ItemKind>) {
    let items = kinds(s, "items").unwrap_or_default();
    let mut keep = kinds(s, "keep").unwrap_or_default();
    let at = s.get("keep").map_or(s.at, |v| v.span().start);
    if keep.contains(&ItemKind::Event) {
        s.rd.report(at, "keep can have \"task\" and \"note\". Reshell only reads events");
        keep.retain(|k| *k != ItemKind::Event);
    }
    for k in keep.iter().filter(|k| !items.contains(k)) {
        s.rd.report(at, format!("keep has \"{}\", so items must have it too", k.name()));
    }
    (items, keep)
}

/// What the person is asked for.
pub fn lines(a: &Asks) -> Vec<String> {
    let mut out = vec![];
    if !a.items.is_empty() {
        let all = all_of(&a.items);
        out.push(format!("see your {all}, those in Reshell and those in everything that you have connected"));
    }
    if !a.keep.is_empty() {
        out.push(format!("add, change and remove {} in Reshell when you click", all_of(&a.keep)));
    }
    out
}

/// A source with `from = "items"`. What it has without `kinds` is known later: see [`fill`].
pub fn read(s: &Section) -> Option<Items> {
    let day = s.text("day").and_then(|(t, at)| match t.trim().strip_prefix("my.") {
        Some(n) if !n.is_empty() => Some(n.to_string()),
        _ => {
            s.rd.report(at, "day must be the name of a text of this skin, such as \"my.day\"");
            None
        }
    });
    let days = |key| s.number(key, 0.0..=FARTHEST).map(|n| n.round() as u16);
    let kinds = kinds(s, "kinds").unwrap_or_default();
    let (back, ahead) = (days("back").unwrap_or(0), days("ahead").unwrap_or(0));
    let undated = s.flag("undated").unwrap_or(day.is_none());
    Some(Items { kinds, day, back, ahead, undated })
}

/// A source that names no kinds has all that the skin may see.
pub fn fill(feeds: &mut [Feed], may: &[ItemKind]) {
    for f in feeds {
        if let Origin::Items(i) = &mut f.from
            && i.kinds.is_empty()
        {
            i.kinds = may.into();
        }
    }
}

pub fn check(rd: &Reader, skin: &Skin, at: usize, i: &Items) {
    if skin.asks.items.is_empty() {
        return rd.report(at, "this needs permission: add items = [\"event\", \"task\"] under [permissions]");
    }
    for k in i.kinds.iter().filter(|k| !skin.asks.items.contains(k)) {
        rd.report(at, format!("this needs permission: add \"{}\" to items under [permissions]", k.name()));
    }
}

/// `"add task my.line"`, also with `on my.day` after it, `"finish item"`, `"remove item"` and `"read items"`.
pub fn action(what: &str, with: &str) -> Result<Action, String> {
    match (what, with) {
        ("finish", "item") => return Ok(Action::FinishItem),
        ("remove", "item") => return Ok(Action::RemoveItem),
        ("read", "items") => return Ok(Action::ReadItems),
        ("read", _) => return Err("read is written as \"read items\"".into()),
        ("finish" | "remove", _) => return Err(format!("{what} is written as \"{what} item\"")),
        _ => {}
    }
    let words: Vec<&str> = with.split_whitespace().collect();
    let own = |s: &str| s.strip_prefix("my.").filter(|n| !n.is_empty()).map(str::to_string);
    let read = || {
        let (kind, rest) = words.split_first()?;
        let kind = ItemKind::parse(kind).filter(|k| *k != ItemKind::Event)?;
        Some(match rest {
            [text] => Action::AddItem(kind, own(text)?, None),
            [text, "on", day] => Action::AddItem(kind, own(text)?, Some(own(day)?)),
            _ => return None,
        })
    };
    let how = "add is written as \"add task my.line\" or \"add note my.line\", with \"on my.day\" after it for a day";
    read().ok_or_else(|| how.into())
}

/// Mistakes with these actions that only show when the whole file has been read.
pub fn check_action(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    let keep = &skin.asks.keep;
    let need = "needs permission: add keep = [\"task\"] under [permissions]";
    let items = |n: &str| matches!(skin.feed(n).map(|f| &f.from), Some(Origin::Items(_)));
    let word = match a {
        // The source itself has to have the permission to see them.
        Action::ReadItems => {
            if !skin.feeds.iter().any(|f| items(&f.name)) {
                rd.report(at, "\"read items\" needs a source with from = \"items\"");
            }
            return;
        }
        Action::AddItem(kind, ..) => {
            if !keep.contains(kind) {
                let n = kind.name();
                rd.report(
                    at,
                    format!("\"add {n}\" needs permission: add \"{n}\" to keep under [permissions]"),
                );
            }
            return;
        }
        Action::FinishItem => "finish item",
        Action::RemoveItem => "remove item",
        _ if keep.is_empty() => return rd.report(at, format!("\"undo remove\" {need}")),
        _ => return,
    };
    if !crate::read_feed::listed(skin, &items) {
        rd.report(at, format!("\"{word}\" only works in a list of a source with from = \"items\""));
    } else if keep.is_empty() {
        rd.report(at, format!("\"{word}\" {need}"));
    } else if *a == Action::FinishItem && !keep.contains(&ItemKind::Task) {
        rd.report(at, "\"finish item\" needs permission: add \"task\" to keep under [permissions]");
    }
}

/// The day that a clock shows.
pub fn today(t: &LocalTime) -> Option<Day> {
    Day::new(t.year.into(), t.month.into(), t.day.into())
}

impl Session {
    /// A day that this text of the skin has.
    fn day(&self, own: &str) -> Option<Day> {
        Day::parse(self.my.get(own)?.show().trim())
    }

    /// Which days and kinds a source has to show now. `None`: it shows none of them, or its text is no day.
    pub fn span(&self, from: &Origin, today: Day) -> Option<Span> {
        let Origin::Items(i) = from else { return None };
        let day = match &i.day {
            Some(own) => self.day(own)?,
            None => today,
        };
        Some(Span {
            kinds: i.kinds.clone(),
            from: day.plus(-i32::from(i.back)),
            to: day.plus(i.ahead.into()),
            today,
            undated: i.undated,
        })
    }

    /// `"add task my.line"`. Nothing typed is nothing to keep.
    pub(crate) fn add_item(&mut self, kind: ItemKind, text: &str, day: Option<&str>) {
        let line = self.my.get(text).map(Val::show).unwrap_or_default();
        let line: String = line.trim().chars().take(LONGEST_LINE).collect();
        if line.is_empty() {
            return;
        }
        let day = day.and_then(|d| self.day(d)).map(|d| d.to_string());
        self.effects.push(Effect::AddItem { kind, text: line, day });
    }

    /// The `id` of the entry that was clicked, if Reshell keeps it.
    pub(crate) fn kept_item(&self, skin: &Skin, key: &str) -> Option<String> {
        let (Source::Data(feed), _) = self.entry_at(skin, key)? else { return None };
        matches!(skin.feed(feed)?.from, Origin::Items(_)).then_some(())?;
        let entry = self.entry(skin, key)?;
        matches!(entry.get("own"), Some(Val::Flag(true))).then_some(())?;
        Some(entry.get("id")?.show())
    }
}
