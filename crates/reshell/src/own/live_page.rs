//! "Live values": what the chosen skin knows and does at this moment, for whoever makes it. Without it a maker has to guess whether a
//! source gives nothing, or a name is wrong.
//!
//! Invariants:
//! - It only looks. Nothing is read for it that the open panels of the skin do not read anyway.
//! - A timer runs as long as this page can be seen, and not a moment longer.
//! - No secret is ever here: a session does not have any. Of files, notifications, copied texts, calendars and searches it says how
//!   many there are and never what is in them, also when a script has kept or printed it: see `withheld.rs`.
use super::facts::text;
use super::shelves::Page;
use super::withheld::{Open, private};
use crate::app::App;
use crate::base::clean;
use crate::desk::Desk;
use crate::region;
use crate::wanted::explained;
use crate::words::{self, say};
use reshell_skin::{Answer, AskKind, Record, Val, World, tells_who};

pub const ORDERS: [&str; 1] = ["live"];
const PAGE: &str = "live";
/// Among the timers of `app.rs`, below those of the skins.
pub const LIVE: usize = 47;
const EVERY_MS: u32 = 500;
/// Entries of a list that are shown.
const MOST_ENTRIES: usize = 3;
/// Lines on the page. The rest would be more than anybody reads.
const MOST_ROWS: usize = 400;

/// One line: the heading of a part, or a name and what it is now.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    head: bool,
    name: String,
    says: String,
}

fn row(name: impl Into<String>, says: impl AsRef<str>) -> Row {
    Row { head: false, name: name.into(), says: clean(says.as_ref()) }
}

#[derive(Default)]
struct Rows(Vec<Row>);

impl Rows {
    /// A part of the page. Without any lines it says so.
    fn part(&mut self, title: String, none: String, rows: Vec<Row>) {
        self.0.push(Row { head: true, name: title, says: String::new() });
        if rows.is_empty() {
            self.0.push(row("", none));
        }
        self.0.extend(rows);
    }
}

fn shown(v: &Val, open: &Open) -> String {
    match v {
        Val::Nothing => say!("nothing"),
        Val::Text(t) if t.is_empty() => say!("an empty text"),
        Val::Text(t) => open.show(t),
        Val::List(l) if l.len() == 1 => say!("a list with 1 entry"),
        Val::List(l) => say!("a list with {n} entries", n = l.len()),
        Val::Picture(..) => say!("a picture"),
        v => v.show(),
    }
}

/// The fields of one entry in one line.
fn entry(e: &Record, open: &Open) -> String {
    e.iter().map(|(n, v)| format!("{} = {}", open.show(n), shown(v, open))).collect::<Vec<_>>().join(", ")
}

fn how(d: &Desk, place: usize, a: Option<&Answer>) -> String {
    let feed = &d.live.skin().feeds[place];
    let read = d.feeding.iter().any(|s| s.feed == place);
    let mut out = match a {
        _ if !d.may_see(&feed.from) => {
            return say!("It waits until you allow it, above on the page of the skin.");
        }
        _ if !d.ready(feed) => return say!("It waits for something that you have to fill in."),
        Some(a) if a.known && a.age == 0 => say!("It answered less than a minute ago."),
        Some(a) if a.known && a.age == 1 => say!("It answered 1 minute ago."),
        Some(a) if a.known => say!("It answered {n} minutes ago.", n = a.age),
        _ if !read => return say!("It is not read, because no open panel shows it."),
        _ => say!("It waits for its first answer."),
    };
    if let Some(why) = a.and_then(|a| a.failed.as_ref()) {
        out += " ";
        out += &say!("The last try has failed: {why}.", why = words::of(why));
    }
    if !read {
        out += " ";
        out += &say!("Not read any more, because no open panel shows it.");
    }
    out
}

fn source(d: &Desk, place: usize) -> Vec<Row> {
    let feed = &d.live.skin().feeds[place];
    let answer = d.session.fed.get(&feed.name).map(|a| &**a);
    let name = format!("data.{}", feed.name);
    let what = explained(feed);
    let mut out =
        vec![row(&name, what.split_once(": ").map_or(&what[..], |w| w.1)), row("", how(d, place, answer))];
    let Some(a) = answer.filter(|a| a.known && d.may_see(&feed.from)) else { return out };
    let (secret, all) = (private(&feed.from), Open::all());
    for field in feed.from.values() {
        let v = a.get(field);
        let says = match &v {
            Val::Text(t) if secret && !t.is_empty() => {
                say!("a text, not shown because it is from what is yours")
            }
            v => shown(v, &all),
        };
        out.push(row(format!("{name}.{field}"), says));
    }
    if feed.from.lists() {
        let fields = feed.from.fields().join(", ");
        let says = shown(&Val::List(a.list.clone()), &all);
        out.push(row(say!("entries"), say!("{list}, each with {fields}", list = says, fields = fields)));
        if secret {
            out.push(row("", say!("What is in them is yours, so it is not shown here.")));
        } else {
            let first = a.list.iter().take(MOST_ENTRIES).enumerate();
            out.extend(first.map(|(i, e)| row(say!("entry {n}", n = i + 1), entry(e, &all))));
        }
    }
    out
}

/// All that there is to say about the skin of this desk.
fn rows(d: &Desk, world: &World) -> Vec<Row> {
    let (skin, s) = (d.live.skin(), &d.session);
    let mut out = Rows::default();
    let wrong = d.live.problems().into_iter().flat_map(|p| &p.0).map(|p| row("", p.to_string()));
    let stopped = d
        .scripts
        .stopped
        .iter()
        .map(|(panel, p)| row(panel, say!("its script was stopped: {mistake}", mistake = p)));
    let silent = d.silent_sources().into_iter().map(|s| row("", words::of(&s)));
    let left = d.live.left_out().iter().map(|l| row("", l.what.to_string()));
    out.part(say!("Mistakes"), say!("None."), wrong.chain(stopped).chain(silent).chain(left).collect());
    if !d.shown {
        let off = say!("The skin is off, so nothing is read for it and nothing happens in it.");
        out.part(say!("Now"), off, vec![]);
        return numbered(out);
    }
    let script = |w: &str| d.live.scripts().values().any(|s| reshell_script::mentions(s, w));
    let readings = skin.readings(world, &script);
    // People show this page to others when they ask for help.
    let hidden = say!("It is read, but not shown here.");
    let readings = readings.iter().map(|(n, v)| row(n, if tells_who(n) { &hidden } else { v })).collect();
    out.part(say!("Readings of the computer"), say!("It uses none."), readings);
    let sources = (0..skin.feeds.len()).flat_map(|i| source(d, i)).collect();
    out.part(say!("Its sources"), say!("It has none."), sources);

    let open = Open::of(d);
    let mut own = vec![];
    for (name, v) in &s.my {
        own.push(row(format!("my.{name}"), shown(v, &open)));
        if let Val::List(l) = v {
            let first = l.iter().take(MOST_ENTRIES).enumerate();
            own.extend(first.map(|(i, e)| row(say!("entry {n}", n = i + 1), entry(e, &open))));
        }
    }
    out.part(say!("Its own values"), say!("It has none."), own);
    let asked = skin.ask.iter().map(|a| {
        let is = s.ask.get(&a.name);
        let says = match (&a.kind, is) {
            (AskKind::Secret { .. }, _) => say!("a secret, never shown"),
            (AskKind::Folder, Some(_)) => say!("a folder of yours"),
            (_, is) => is.map_or_else(|| say!("nothing"), Val::show),
        };
        row(format!("ask.{}", a.name), says)
    });
    let asked: Vec<Row> = asked.collect();
    if !asked.is_empty() {
        out.part(say!("What you have filled in"), String::new(), asked);
    }
    let states = s.states_on().map(|(of, state)| row(of, state)).collect();
    out.part(say!("States that are on"), say!("None."), states);
    let panels = (0..skin.panels.len()).filter(|p| s.is_open(skin, *p));
    out.part(
        say!("Open panels"),
        say!("None."),
        panels.map(|p| row(&skin.panels[p].name, say!("open"))).collect(),
    );
    if !d.live.scripts().is_empty() {
        let said = d.scripts.said.iter().map(|(panel, line)| row(panel, open.show(line))).collect();
        out.part(
            say!("What its scripts have printed"),
            say!("Nothing yet. print(\"a word\") in a script comes out here."),
            said,
        );
    }
    numbered(out)
}

fn numbered(all: Rows) -> Vec<Row> {
    let mut all = all.0;
    let more = all.len().saturating_sub(MOST_ROWS);
    if more > 0 {
        all.truncate(MOST_ROWS);
        all.push(row("", say!("And {n} more lines.", n = more)));
    }
    all
}

fn values(rows: &[Row]) -> Record {
    let one = |(i, r): (usize, &Row)| {
        Record::from([
            ("id".into(), text(i.to_string())),
            ("head".into(), Val::Flag(r.head)),
            ("name".into(), text(&r.name)),
            ("says".into(), text(&r.says)),
        ])
    };
    Record::from([("live".into(), Val::List(rows.iter().enumerate().map(one).collect()))])
}

impl App {
    /// Empty on all other pages, so it costs nothing there.
    pub(super) fn live_values(&self) -> Record {
        if self.browse.page != Page::Fixed(PAGE) {
            return values(&[]);
        }
        let world = World {
            apps: &self.buttons,
            programs: &self.programs.list,
            tray: &self.tray_icons.list,
            active: self.active.map(|a| a as u64),
            pins: &self.bar.pins,
            notices: self.bar.notices(&self.desk),
            names: region::of(self.desk.live.skin(), self.names),
            ..World::of(&self.data)
        };
        values(&rows(&self.desk, &world))
    }

    /// True when it was that.
    pub(super) fn obey_live(&mut self, order: &str) -> bool {
        let ours = ORDERS.contains(&order);
        if ours {
            self.turn_to(Page::Fixed(PAGE));
        }
        ours
    }

    /// After each change of the control panel: the page keeps up as long as somebody can see it.
    pub(super) fn follow_live(&mut self) {
        let seen = self.panel.as_ref().is_some_and(|p| p.visible());
        let wanted = seen && self.browse.page == Page::Fixed(PAGE) && self.editor.is_none();
        if wanted != std::mem::replace(&mut self.live, wanted) {
            if wanted { self.timer(LIVE, EVERY_MS) } else { self.stop(LIVE) }
        }
    }

    /// Only the values of this page. Everything else in the control panel says itself when it is different.
    pub fn live_again(&mut self) {
        let new = self.live_values();
        let Some(p) = &mut self.panel else { return };
        let same = new.iter().all(|(n, v)| p.session.my.get(n) == Some(v));
        if !same {
            p.session.my.extend(new);
            p.changed = true;
        }
    }
}

/// For the tests of the pages.
#[cfg(test)]
pub fn made() -> Record {
    let one = |i: usize| match i % 8 {
        0 => Row { head: true, name: "A part of the page".into(), says: String::new() },
        1 => row("", "Something without a name, in many words. ".repeat(4)),
        _ => {
            row("data.a_long_name.and_a_longer_one_that_goes_on", "What it is now, in many words. ".repeat(5))
        }
    };
    values(&(0..40).map(one).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::{Data, Files, parse};
    use std::path::PathBuf;
    use std::rc::Rc;

    const SKIN: &str = r#"
[permissions]
folders = ["Desktop"]
clipboard = true
web = ["api.example.org"]
[ask.key]
label = "The key"
kind = "secret"
to = "api.example.org"
[ask.town]
label = "Your town"
default = "London"
[data.gpu]
from = "counter"
counter = '\GPU Engine(*)\Utilization Percentage'
join = "sum"
[data.top]
from = "counter"
counter = '\Process(*)\% Processor Time'
[data.files]
from = "folder"
folder = "Desktop"
[data.copied]
from = "clipboard"
[panel.a]
content = ["b"]
[panel.c]
open = false
content = ["b"]
[part.b]
text = "{cpu} {data.gpu.value} {ask.town}"
"#;

    fn desk() -> Desk {
        let mut d = Desk::new(PathBuf::new(), parse(SKIN).unwrap(), 1);
        d.live.offer(Files::only(Ok(SKIN.into())), &|_, _| Ok(()));
        (d.shown, d.leave, d.clips) = (true, Some(true), Some(true));
        d
    }
    fn is(name: &str) -> Record {
        Record::from([
            ("name".into(), text(name)),
            ("text".into(), text(name)),
            ("value".into(), Val::Num(7.0)),
        ])
    }
    fn known(list: Vec<Record>) -> Rc<Answer> {
        let values = Record::from([
            ("count".into(), Val::Num(list.len() as f64)),
            ("value".into(), Val::Num(31.0)),
            ("here".into(), text("a private folder")),
        ]);
        Rc::new(Answer { values, list, known: true, age: 2, ..Answer::default() })
    }
    fn page(d: &Desk) -> String {
        let data = Data { cpu: Some(12), ..Data::default() };
        let all = rows(d, &World::of(&data));
        all.iter().map(|r| format!("{}|{}\n", r.name, r.says)).collect()
    }

    #[test]
    fn it_says_what_the_skin_knows_now() {
        let mut d = desk();
        d.session.fed.insert("gpu".into(), known(vec![]));
        d.session.fed.insert("top".into(), known(vec![is("one"), is("two"), is("three"), is("four")]));
        d.session.my.insert("n".into(), Val::Num(3.0));
        let got = page(&d);
        for part in [
            "cpu|12\n",
            "data.gpu.value|31\n",
            "It answered 2 minutes ago",
            "a list with 4 entries, each with name, value",
            "entry 3|name = three",
            "my.n|3\n",
            "ask.town|",
            "a|open\n",
        ] {
            assert!(got.contains(part), "{part}\n{got}");
        }
        assert!(!got.contains("entry 4") && !got.contains("memory") && !got.contains("c|open"), "{got}");
        let failed = Answer { failed: Some("no such counter".into()), ..Answer::default() };
        d.session.fed.insert("gpu".into(), Rc::new(failed));
        assert!(page(&d).contains("[data.gpu]: no such counter"));
    }

    #[test]
    fn what_is_the_persons_own_is_only_counted() {
        let mut d = desk();
        d.session.fed.insert("files".into(), known(vec![is("my diary.txt"), is("letter to Ada")]));
        d.session.fed.insert("copied".into(), known(vec![is("hunter2")]));
        // Also when a script has kept one, by itself or in a list of its own.
        d.session.my.insert("last".into(), text("Copied: hunter2"));
        d.session.my.insert("list".into(), Val::List(vec![is("my diary.txt")]));
        d.session.my.insert("half".into(), text("diar"));
        d.session.my.insert("view".into(), text("counter"));
        d.scripts.said.push_back(("a".into(), "from Ada".into()));
        let got = page(&d);
        for secret in ["diar", "Ada", "hunter2", "private folder"] {
            assert!(!got.contains(secret), "{secret}\n{got}");
        }
        for part in [
            "data.files.count|2\n",
            "a list with 1 entry",
            "my.last|…\n",
            "my.view|counter\n",
            "ask.key|a secret",
        ] {
            assert!(got.contains(part), "{part}\n{got}");
        }
        // Without a yes, not even how many.
        d.clips = None;
        let got = page(&d);
        assert!(got.contains("waits until you allow it") && !got.contains("data.copied.count"), "{got}");
    }

    #[test]
    fn who_and_where_the_person_is_does_not_stand_there() {
        let src = "[permissions]\nweb = ['ping 192.168.1.1']\n[data.router]\nfrom = 'ping'\nhost = '192.168.1.1'\n[my]\nkept = ''\n\
                   [panel.a]\ncontent = ['b']\n[part.b]\ntext = '{user} {data.router.ms} {my.kept}'\n";
        let mut d = Desk::new(PathBuf::new(), parse(src).unwrap(), 1);
        d.live.offer(Files::only(Ok(src.into())), &|_, _| Ok(()));
        (d.shown, d.leave, d.needs.identity) = (true, Some(true), true);
        d.session.my.insert("kept".into(), text("Hello Ada"));
        d.session.fed.insert("router".into(), known(vec![]));
        let names = reshell_skin::Identity { computer: "DESK".into(), user: "Ada".into() };
        let data = Data { identity: Some(names), ..Data::default() };
        let got: String =
            rows(&d, &World::of(&data)).iter().map(|r| format!("{}|{}\n", r.name, r.says)).collect();
        assert!(got.contains("user|It is read, but not shown here."), "{got}");
        assert!(got.contains("It answered 2 minutes ago"), "a ping is no secret\n{got}");
        assert!(!got.contains("Ada") && !got.contains("DESK"), "{got}");
    }

    #[test]
    fn a_skin_that_is_off_says_only_its_mistakes() {
        let mut d = desk();
        d.shown = false;
        let got = page(&d);
        assert!(
            got.contains("Mistakes|") && got.contains("The skin is off") && !got.contains("cpu"),
            "{got}"
        );
    }
}
