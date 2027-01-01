//! What waits for an answer of the person, for the skins that show it: new notifications with buttons, and programs that ask
//! through `reshell --ask`. A press goes to whoever asked.
//!
//! Invariants:
//! - Only a click of the person answers, in a skin that they allow to. A script cannot.
//! - A press does not count when the question has only just come, or right after another press. It was meant for what was there before.
//! - What they say is in no message, no file and no picture, and goes only to skins that may see it.
//! - A question that no skin can show is not kept: whoever asks is told at once that nobody answers.
use crate::app::App;
use crate::desk::Desk;
use crate::events::{Event, post};
use crate::file_icons::Whose;
use crate::files::{Card, Files, Seen};
use crate::home;
use crate::sources::News;
use crate::unread::Unread;
use crate::wanted::About;
use reshell_skin::{Control, MOST_ENTRIES, Origin, Record, Val};
use reshell_sources::{AskNews, Asks, MOST_ANSWERS, Notice, Question, Reply, clock, door, local};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

/// How long one has to be there before a press counts. The hand is on its way before the eye has seen that something else is there.
const SETTLED: Duration = Duration::from_millis(600);

/// One that a program asks directly.
struct Asked {
    number: u64,
    question: Question,
    reply: Reply,
    came: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum From {
    /// The number of the notification, and when it came.
    Notice(u32, i64),
    Asked(u64),
}

pub struct Questions {
    door: Asks,
    asked: Vec<Asked>,
    /// The notifications that have buttons.
    noticed: Vec<Notice>,
    /// What the entries that skins have stand for, and since when they are there.
    told: HashMap<u64, (From, Instant)>,
    pressed: Option<Instant>,
    last: Option<Seen>,
}

/// The door of this Reshell, or of the one that a program asks.
pub fn place() -> String {
    door(&home::own("Ask"))
}

fn text(t: &str) -> Val {
    if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) }
}

impl Default for Questions {
    fn default() -> Questions {
        Questions {
            door: Asks::new(place(), |n| post(Event::Source(Box::new(News::Ask(n))))),
            asked: vec![],
            noticed: vec![],
            told: HashMap::new(),
            pressed: None,
            last: None,
        }
    }
}

/// What a skin gets to see of one.
fn entry(files: &Files, from: From, q: &Question, time: &str) -> (Record, Card) {
    let whose = Whose::Program(q.program.clone());
    let id = match from {
        // The same as in a list of notifications.
        From::Notice(n, _) => files.number(("notice", n, time)),
        From::Asked(n) => files.number(("asked", n)),
    };
    let card = Card {
        id,
        file: String::new(),
        below: vec![],
        folder: false,
        picture: files.number(&whose),
        whose,
        stamp: Default::default(),
        // It is counted where the notifications are.
        notice: None,
        clip: None,
        voice: None,
        found: None,
    };
    let texts = [("app", &q.app[..]), ("title", &q.title), ("text", &q.text), ("time", time)];
    let mut r: Record = texts.map(|(n, t)| (n.to_string(), text(t))).into();
    r.insert("id".into(), Val::Text(id.to_string()));
    r.insert("buttons".into(), Val::Num(q.buttons.len() as f64));
    for i in 0..MOST_ANSWERS {
        r.insert(format!("button_{}", i + 1), text(q.buttons.get(i).map_or("", |b| b)));
    }
    (r, card)
}

impl Questions {
    /// Keep the notifications that somebody could answer.
    pub fn hear(&mut self, all: &[Notice]) {
        self.noticed = all.iter().filter(|n| !n.buttons.is_empty()).cloned().collect();
    }

    /// All that wait now, the newest first. `None`: nothing is new.
    fn sum(&mut self, files: &Files, unread: &Unread, now: Instant) -> Option<Seen> {
        let mut all: Vec<(i64, From, Record, Card)> = vec![];
        for n in &self.noticed {
            let (app, program) = n.program.as_ref().map_or(("", ""), |p| (&p.name[..], &p.id[..]));
            if unread.is_new(program, n.came) {
                let (title, text) = (n.title.clone(), n.text.clone());
                let (app, program, buttons) = (app.into(), program.into(), n.buttons.clone());
                let from = From::Notice(n.id, n.came);
                let (r, c) = entry(files, from, &Question { app, title, text, buttons, program }, &n.time);
                all.push((n.came, from, r, c));
            }
        }
        for a in &self.asked {
            let time = local(a.came).unwrap_or_default();
            let (r, c) = entry(files, From::Asked(a.number), &a.question, &time);
            all.push((a.came, From::Asked(a.number), r, c));
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.0));
        all.truncate(MOST_ENTRIES);
        let old = std::mem::take(&mut self.told);
        let since = |id: u64| old.get(&id).map_or(now, |t| t.1);
        self.told = all.iter().map(|(_, from, _, c)| (c.id, (*from, since(c.id)))).collect();
        let values = Record::from([("count".into(), Val::Num(all.len() as f64))]);
        let (list, cards) = all.into_iter().map(|(_, _, r, c)| (r, c)).unzip();
        let seen = (values, list, cards);
        if self.last.as_ref() == Some(&seen) {
            return None;
        }
        self.last = Some(seen.clone());
        Some(seen)
    }

    /// Which one a press on this entry is for. `None`: the person cannot have meant it.
    fn meant(&mut self, id: u64, now: Instant, between: Duration) -> Option<From> {
        let (from, since) = *self.told.get(&id)?;
        let soon = self.pressed.is_some_and(|p| now.duration_since(p) < between);
        // Also one that does not count holds up the next, for people who click three times.
        self.pressed = Some(now);
        (!soon && now.duration_since(since) >= SETTLED).then_some(from)
    }

    fn take(&mut self, number: u64) -> Option<Asked> {
        let at = self.asked.iter().position(|a| a.number == number)?;
        Some(self.asked.remove(at))
    }

    pub fn has(&self, id: u64) -> bool {
        self.told.contains_key(&id)
    }

    /// The notification that this one is: its number, and when it came.
    pub fn notice(&self, id: u64) -> Option<(u32, i64)> {
        match self.told.get(&id)?.0 {
            From::Notice(n, came) => Some((n, came)),
            From::Asked(_) => None,
        }
    }
}

/// Whether this one shows questions, now or as soon as its panel opens.
fn shows(d: &Desk) -> bool {
    d.shown && d.leave == Some(true) && d.live.skin().feeds.iter().any(|f| f.from == Origin::Questions)
}

impl App {
    /// Whoever asks hears that nobody answers, once no skin that is on can show it any more. A panel that is closed or covered
    /// can come back, and a skin whose files are still being read may be one that shows them.
    pub fn end_unseen_questions(&mut self) {
        if !self.hub.sources.questions.asked.is_empty() && !self.skins().any(|d| shows(d) || d.on && !d.read)
        {
            // Letting go of the reply says so.
            self.hub.sources.questions.asked.clear();
        }
    }

    /// From now on somebody shows them, or nobody does.
    pub fn watch_questions(&mut self, on: bool) {
        let s = &mut self.hub.sources;
        s.notices.buttons(on.then(|| self.bar.unread.since()));
        if on {
            s.questions.door.open();
            // Who asks has an icon and can be opened only when it is on this list. No other skin may have wanted it yet.
            if self.programs.all.is_empty() {
                self.programs.read();
            }
        } else {
            s.questions.noticed.clear();
            s.questions.told.clear();
            s.questions.last = None;
            s.said.remove(&About::Questions);
        }
    }

    /// Tell the skins what waits now, when that is different.
    pub fn tell_questions(&mut self) {
        let s = &mut self.hub.sources;
        if s.wanted.questions
            && let Some(seen) = s.questions.sum(&self.files, &self.bar.unread, Instant::now())
        {
            s.said.entry(About::Questions).or_default().news(Ok(seen));
            self.forget_file_icons();
            self.hear(Some(&About::Questions));
        }
    }

    pub fn ask_news(&mut self, n: AskNews) {
        match n {
            AskNews::Came(number, mut question, reply) => {
                if !self.desks().any(shows) {
                    // Letting go of the reply says so.
                    return;
                }
                // The name can be anything. Only a program that is installed has an icon here and is opened.
                let known = self.programs.all.iter().find(|p| p.id.eq_ignore_ascii_case(&question.program));
                question.program = known.map_or(String::new(), |p| p.id.clone());
                if question.app.is_empty() {
                    question.app = known.map_or(String::new(), |p| p.name.clone());
                }
                self.hub.sources.questions.asked.push(Asked { number, question, reply, came: clock() });
            }
            AskNews::Gone(number) => _ = self.hub.sources.questions.take(number),
        }
        self.tell_questions();
    }

    fn may_answer(&mut self) -> bool {
        // The skin was checked for this, but it costs nothing to be sure.
        self.desk.live.skin().asks.controls.contains(&Control::Answers) && self.allowed()
    }

    /// Press this button of a question, counted from 1, if the person allows the skin to. Only a click gets here.
    pub fn answer(&mut self, id: u64, button: usize) {
        if !self.may_answer() {
            return;
        }
        let between = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let s = &mut self.hub.sources;
        let Some(button) = button.checked_sub(1) else { return };
        match s.questions.meant(id, Instant::now(), between) {
            Some(From::Notice(n, came)) => {
                s.notices.press(n, came, button);
                // It comes back when that did not work.
                s.questions.noticed.retain(|o| (o.id, o.came) != (n, came));
            }
            Some(From::Asked(n)) => {
                let its = s.questions.asked.iter().find(|a| a.number == n);
                let Some(word) = its.and_then(|a| a.question.buttons.get(button).cloned()) else { return };
                s.questions.take(n).into_iter().for_each(|a| a.reply.give(word.clone()));
            }
            None => return,
        }
        self.tell_questions();
    }

    /// Take these away without an answer. Whoever asked directly hears that there is none.
    pub fn put_away(&mut self, ids: &[u64]) {
        let of = |s: &crate::sources::Sources| -> Vec<From> {
            ids.iter().filter_map(|id| s.questions.told.get(id)).map(|t| t.0).collect()
        };
        let all = of(&self.hub.sources);
        if all.is_empty() || !self.may_answer() {
            return;
        }
        let s = &mut self.hub.sources;
        for from in all {
            match from {
                From::Notice(n, came) => {
                    s.notices.dismiss(vec![n]);
                    s.questions.noticed.retain(|o| (o.id, o.came) != (n, came));
                }
                From::Asked(n) => _ = s.questions.take(n),
            }
        }
        self.tell_questions();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_sources::Program;

    fn notice(id: u32, came: i64, buttons: &[&str]) -> Notice {
        Notice {
            id,
            came,
            title: format!("Letter {id}"),
            program: Some(Program { name: "Mail".into(), id: "Id.Of.Mail".into() }),
            time: "2026-12-29T12:30:05".into(),
            buttons: buttons.iter().map(|b| b.to_string()).collect(),
            ..Default::default()
        }
    }
    fn asked(number: u64, came: i64) -> Asked {
        let buttons = vec!["Yes".into(), "No".into()];
        let question =
            Question { app: "Backup".into(), title: "Go on?".into(), buttons, ..Default::default() };
        Asked { number, question, reply: Reply::nowhere(), came }
    }

    #[test]
    fn a_skin_shows_them_only_while_it_is_on_and_allowed() {
        let of = |from: &str| {
            let src = format!("[permissions]\nnotifications=true\n[data.d]\nfrom='{from}'");
            let skin = reshell_skin::parse(&src).unwrap_or_else(|e| panic!("{e}"));
            let mut d = Desk::new(Default::default(), skin, 1);
            (d.shown, d.leave) = (true, Some(true));
            d
        };
        let mut d = of("questions");
        // None of its panels is on the screen, but one can come.
        assert!(shows(&d) && !d.visible() && !shows(&of("notifications")));
        d.leave = None;
        assert!(!shows(&d));
        d.leave = Some(true);
        d.clear();
        assert!(!shows(&d), "it was switched off");
    }

    #[test]
    fn what_waits_is_told_the_newest_first() {
        let (mut q, f, mut u, now) =
            (Questions::default(), Files::default(), Unread::new(100), Instant::now());
        q.hear(&[notice(1, 90, &["Old"]), notice(2, 110, &["Reply"]), notice(3, 120, &[])]);
        q.asked = vec![asked(1, 130), asked(2, 105)];
        let (values, list, cards) = q.sum(&f, &u, now).unwrap();
        assert_eq!(values["count"], Val::Num(3.0));
        let of = |r: &Record| ["app", "title", "button_1", "button_2", "buttons"].map(|n| r[n].show());
        assert_eq!(of(&list[0]), ["Backup", "Go on?", "Yes", "No", "2"]);
        assert_eq!(of(&list[1])[..3], ["Mail", "Letter 2", "Reply"]);
        assert_eq!((&list[1]["button_2"], &list[2]["title"]), (&Val::Nothing, &Val::Text("Go on?".into())));
        assert!(!format!("{values:?}{list:?}").contains("Id.Of"), "what Windows calls a program stays here");
        // They are not counted a second time as notifications.
        assert!(cards.iter().all(|c| c.notice.is_none() && q.has(c.id)));
        // A click on one still finds it.
        assert_eq!(cards.iter().map(|c| q.notice(c.id)).collect::<Vec<_>>(), [None, Some((2, 110)), None]);
        assert_eq!(q.sum(&f, &u, now), None, "nothing is new");
        // The person has been at the program since. A program that asks directly still waits.
        u.see("id.of.mail", 115);
        assert_eq!(q.sum(&f, &u, now).unwrap().1.len(), 2);
        q.take(1);
        assert_eq!(q.sum(&f, &u, now).unwrap().1.len(), 1);
    }

    #[test]
    fn a_press_counts_only_when_it_can_be_meant() {
        let (mut q, f, u, now) = (Questions::default(), Files::default(), Unread::new(0), Instant::now());
        let double = Duration::from_millis(500);
        q.asked = vec![asked(1, 10)];
        let one = q.sum(&f, &u, now).unwrap().2[0].id;
        let at = |ms| now + Duration::from_millis(ms);
        // It came under the mouse just before the click.
        assert_eq!(q.meant(one, at(300), double), None);
        assert_eq!(q.meant(one, at(700), double), None, "the second half of a double click");
        assert_eq!(q.meant(one, at(1300), double), Some(From::Asked(1)));
        // Another one is new, and the first has been there for long.
        q.asked.push(asked(2, 20));
        let two = q.sum(&f, &u, at(2000)).unwrap().2[0].id;
        assert_eq!(q.meant(two, at(2100), double), None);
        assert_eq!(q.meant(one, at(3000), double), Some(From::Asked(1)));
        assert_eq!(q.meant(7, at(9000), double), None, "nobody has asked this");
    }
}
