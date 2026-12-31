//! Three versions of a text become one: what it was made from (`old`), what that is today (`new`), and what somebody has
//! made of it (`mine`). It goes by lines, and knows nothing of files or of Windows.
//!
//! Invariants:
//! - When only one side has changed something, the result is that side.
//! - Changes on different lines both count, also on lines next to each other. When both have changed the same lines, `mine` stays
//!   and the place is told as a collision. So nothing of `mine` is ever lost, and nothing of `new` goes in silence.
//! - Lines of `mine` stay as they are, with their endings. Lines from `new` get the ending that `mine` has.
//! - It ends in good time for any two files that a skin may have, see `lines.rs`.
//!
//! Two things that lie side by side are more than lines, and count as the same place:
//! - Both have added something between the same two lines. Which one belongs first nobody can tell, and in a skin file the
//!   second one could land in the section of the first.
//! - One has added below something that the other has deleted. In a skin file the new line would go to the section above.
mod lines;

use lines::{Edit, edits};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Where something is different.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// In the result, from 1.
    pub line: usize,
    /// The heading above it, such as `[part.clock]`. Empty for a file without any.
    pub under: String,
    /// The lines of `old`. Empty: something was added.
    pub had: Vec<String>,
    /// The lines of `new`. Empty: something was taken out.
    pub has: Vec<String>,
    /// The lines that stay in a collision. Empty: `mine` has deleted them.
    pub mine: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merged {
    pub text: String,
    /// What came over from `new`.
    pub taken: Vec<Spot>,
    /// Where both had changed the same, and `mine` stayed.
    pub collisions: Vec<Spot>,
}

/// What the text is, because a skin file has one more way to go wrong: no name may be in it twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// TOML. A setting that both have added in different places counts as a collision.
    Settings,
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Nobody has changed it, or only `mine`, or both in the same way.
    Mine,
    Theirs,
    Collision,
}

/// A piece of all three.
struct Region {
    kind: Kind,
    old: Range<usize>,
    new: Range<usize>,
    mine: Range<usize>,
}

const MARK: &str = "\u{feff}";

pub fn merge(old: &str, new: &str, mine: &str, what: Text) -> Merged {
    // Some editors put a mark before the first line. It is no change to that line.
    let bare = |t| str::strip_prefix(t, MARK).unwrap_or(t);
    let [o, n, m] = [old, new, mine].map(|t| split(bare(t)));
    let mut all = regions(&o, &n, &m);
    if what == Text::Settings {
        // What is still wrong after so many goes, the check of the file finds.
        for _ in 0..50 {
            if !twice(&mut all, &n, &m) {
                break;
            }
        }
    }
    let mut out = Merged::default();
    let mut lines: Vec<(&str, &str)> = vec![];
    let ending = ending_of(&m).or(ending_of(&n)).unwrap_or("\n");
    let texts = |all: &[(&str, &str)]| all.iter().map(|l| l.0.to_string()).collect::<Vec<_>>();
    let mut under = String::new();
    for r in &all {
        if r.kind != Kind::Mine {
            let spot = Spot {
                line: lines.len() + 1,
                under: under.clone(),
                had: texts(&o[r.old.clone()]),
                has: texts(&n[r.new.clone()]),
                mine: if r.kind == Kind::Collision { texts(&m[r.mine.clone()]) } else { vec![] },
            };
            if r.kind == Kind::Theirs { &mut out.taken } else { &mut out.collisions }.push(spot);
        }
        let from = lines.len();
        if r.kind == Kind::Theirs {
            lines.extend(n[r.new.clone()].iter().map(|l| (l.0, ending)));
        } else {
            lines.extend(&m[r.mine.clone()]);
        }
        if what == Text::Settings
            && let Some(h) = lines[from..].iter().rev().find_map(|l| heading(l.0))
        {
            under = h.into();
        }
    }
    // The end of the file is a thing of its own: who has changed it counts.
    let ends = |all: &[(&str, &str)]| all.last().is_none_or(|l| !l.1.is_empty());
    let with = if ends(&m) == ends(&o) { ends(&n) } else { ends(&m) };
    let last = lines.len().saturating_sub(1);
    out.text += if mine.starts_with(MARK) { MARK } else { "" };
    for (i, (text, end)) in lines.iter().enumerate() {
        out.text += text;
        out.text += match (i == last, end.is_empty()) {
            (true, _) if !with => "",
            (_, true) => ending,
            _ => end,
        };
    }
    // Who has changed nothing gets the others byte for byte, also in what does not count as a change above.
    if old == mine {
        out.text = new.into();
    }
    out
}

/// Each line with its ending, which only the last one can be without.
fn split(text: &str) -> Vec<(&str, &str)> {
    let one = |l| {
        let bare = str::strip_suffix(l, "\n").map_or(l, |b| b.strip_suffix('\r').unwrap_or(b));
        l.split_at(bare.len())
    };
    text.split_inclusive('\n').map(one).collect()
}

/// The one that most lines have.
fn ending_of<'a>(all: &[(&str, &'a str)]) -> Option<&'a str> {
    let [long, short] = ["\r\n", "\n"].map(|e| all.iter().filter(|l| l.1 == e).count());
    let wanted = if long > short { "\r\n" } else { "\n" };
    all.iter().map(|l| l.1).find(|e| *e == wanted)
}

fn heading(line: &str) -> Option<&str> {
    let line = line.trim();
    let (inner, _) = line.strip_prefix('[')?.split_once(']')?;
    let whole = inner.trim_start_matches('[').trim();
    // The next line of a list, such as `["a", "b"],`, is none.
    let name = |c: char| c.is_alphanumeric() || " ._-\"'<>=!()&|:%+/*".contains(c);
    let quoted = whole.starts_with(['"', '\'']);
    let end = inner.len() + if line.starts_with("[[") { 3 } else { 2 };
    if whole.is_empty() || quoted || !whole.chars().all(name) { None } else { line.get(..end) }
}

/// Whether what was added begins with a section of its own, so that it belongs to nothing above it.
fn starts_anew(lines: &[(&str, &str)]) -> bool {
    let first = lines.iter().map(|l| l.0.trim()).find(|l| !l.is_empty() && !l.starts_with('#'));
    first.is_none_or(|l| heading(l).is_some())
}

/// Whether these two of different sides are about the same place.
fn meet(a: &Edit, b: &Edit, a_has: &[(&str, &str)], b_has: &[(&str, &str)]) -> bool {
    let (x, y) = (&a.old, &b.old);
    let below = |added: &Edit, has: &[(&str, &str)], gone: &Edit| {
        added.old.start == gone.old.end && gone.side.is_empty() && !starts_anew(&has[added.side.clone()])
    };
    match (x.is_empty(), y.is_empty()) {
        (true, true) => x.start == y.start,
        (true, false) => y.start < x.start && x.start < y.end || below(a, a_has, b),
        (false, true) => x.start < y.start && y.start < x.end || below(b, b_has, a),
        (false, false) => x.start.max(y.start) < x.end.min(y.end),
    }
}

/// All three from their beginning to their end, in pieces that somebody has changed or nobody has.
fn regions(o: &[(&str, &str)], n: &[(&str, &str)], m: &[(&str, &str)]) -> Vec<Region> {
    let (theirs, ours) = (edits(o, n), edits(o, m));
    let (mut t, mut u) = (theirs.iter().peekable(), ours.iter().peekable());
    let mut out: Vec<Region> = vec![];
    // How far each of them is.
    let (mut at_o, mut at_n, mut at_m) = (0, 0, 0);
    let place = |e: &Edit| (e.old.start, e.old.end);
    loop {
        let theirs_first = match (t.peek(), u.peek()) {
            (None, None) => break,
            (Some(a), Some(b)) => place(a) <= place(b),
            (a, _) => a.is_some(),
        };
        let (mut last_t, mut last_u) = (None, None);
        if theirs_first {
            last_t = t.next()
        } else {
            last_u = u.next()
        }
        let Some(first) = last_t.or(last_u) else { break };
        let (start, mut end) = place(first);
        // What one side has changed can reach over several changes of the other.
        loop {
            if let (Some(a), Some(b)) = (t.peek(), last_u)
                && meet(a, b, n, m)
            {
                last_t = t.next();
            } else if let (Some(a), Some(b)) = (last_t, u.peek())
                && meet(a, b, n, m)
            {
                last_u = u.next();
            } else {
                break;
            }
            end = end.max(last_t.map_or(0, |e| e.old.end)).max(last_u.map_or(0, |e| e.old.end));
        }
        let same = start - at_o;
        push(&mut out, Kind::Mine, (&mut at_o, start), (&mut at_n, same), (&mut at_m, same));
        // Up to the same line of the old one. What comes after the last change is as long on both sides.
        let to = |last: Option<&Edit>, at: usize| match last {
            Some(e) => e.side.end + (end - e.old.end),
            None => at + (end - start),
        };
        let (new, mine) = (at_n..to(last_t, at_n), at_m..to(last_u, at_m));
        let kind = match (last_t, last_u) {
            (Some(_), None) => Kind::Theirs,
            (Some(_), Some(_)) if !same_lines(&n[new.clone()], &m[mine.clone()]) => Kind::Collision,
            _ => Kind::Mine,
        };
        push(&mut out, kind, (&mut at_o, end), (&mut at_n, new.len()), (&mut at_m, mine.len()));
    }
    let rest = o.len() - at_o;
    push(&mut out, Kind::Mine, (&mut at_o, o.len()), (&mut at_n, rest), (&mut at_m, rest));
    out
}

/// `old` goes up to its number, the two others go on by theirs.
fn push(
    out: &mut Vec<Region>,
    kind: Kind,
    old: (&mut usize, usize),
    new: (&mut usize, usize),
    mine: (&mut usize, usize),
) {
    let next = |at: &mut usize, to: usize| {
        let from = std::mem::replace(at, to);
        from..to
    };
    let (new_to, mine_to) = (*new.0 + new.1, *mine.0 + mine.1);
    let (old, new, mine) = (next(old.0, old.1), next(new.0, new_to), next(mine.0, mine_to));
    if !(old.is_empty() && new.is_empty() && mine.is_empty()) {
        out.push(Region { kind, old, new, mine });
    }
}

fn same_lines(a: &[(&str, &str)], b: &[(&str, &str)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0)
}

/// The name of what stands in each line of a skin file: a heading, or a setting under its heading. It reads no TOML, so a line in
/// the middle of a long text can look like a setting. [`twice`] sees to that.
fn names<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<Option<(&'a str, &'a str)>> {
    let mut under = "";
    let key = |c: char| c.is_alphanumeric() || " ._-\"'".contains(c);
    let one = |line: &'a str| {
        if let Some(h) = heading(line) {
            under = h;
            // Each entry of a list of tables has the same heading.
            return (!h.starts_with("[[")).then_some((h, ""));
        }
        let (name, _) = line.split_once('=')?;
        let name = name.trim();
        // A condition can have a sign in it that looks like the end of the name.
        let whole = name.matches('"').count() % 2 == 0;
        (!name.is_empty() && whole && name.chars().all(key)).then_some((under, name))
    };
    lines.map(one).collect()
}

/// Names that are in there once.
fn single<'a>(all: &[(&'a str, &'a str)]) -> HashSet<(&'a str, &'a str)> {
    let mut count: HashMap<_, usize> = HashMap::new();
    names(all.iter().map(|l| l.0)).into_iter().flatten().for_each(|n| *count.entry(n).or_default() += 1);
    count.into_iter().filter(|c| c.1 == 1).map(|c| c.0).collect()
}

/// Something that came over is there already, further up or down. True: that has been put right by leaving it out, and what
/// follows from it has to be looked at again.
fn twice(all: &mut [Region], n: &[(&str, &str)], m: &[(&str, &str)]) -> bool {
    // What stands in either of them twice is no name but something that looks like one.
    let (its, mine) = (single(n), single(m));
    let lines = |r: &Region| {
        if r.kind == Kind::Theirs { &n[r.new.clone()] } else { &m[r.mine.clone()] }
    };
    let text = all.iter().flat_map(|r| lines(r).iter().map(|l| l.0));
    let found = names(text);
    let mut at = 0;
    let mut there: HashSet<(&str, &str)> = HashSet::new();
    for r in all.iter() {
        let end = at + lines(r).len();
        if r.kind != Kind::Theirs {
            there.extend(found[at..end].iter().flatten());
        }
        at = end;
    }
    at = 0;
    let mut any = false;
    for r in all.iter_mut() {
        let end = at + lines(r).len();
        let double = |n: &(&str, &str)| there.contains(n) && its.contains(n) && mine.contains(n);
        if r.kind == Kind::Theirs && found[at..end].iter().flatten().any(double) {
            (r.kind, any) = (Kind::Collision, true);
        }
        at = end;
    }
    any
}
