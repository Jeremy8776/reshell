//! The notifications that skins show: a number for each, the icon of its program, going to that program, and dismissing them.
//!
//! What they say goes to a skin only with the leave of the person. It is never written to the disk, nor into a message or a
//! picture of a skin. What Windows calls a notification and its program stays here.
use crate::app::App;
use crate::apps;
use crate::file_icons::Whose;
use crate::files::{Card, Files, Seen};
use reshell_skin::{Control, MOST_ENTRIES, Record, Val};
use reshell_sources::{Notice, Noticed, press_notice};
use std::time::Instant;

fn text(t: &str) -> Val {
    if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) }
}

impl Files {
    fn notice(&self, n: &Notice) -> Card {
        // Windows can use a number again.
        let id = self.number(("notice", n.id, &n.time));
        let whose = Whose::Program(n.program.as_ref().map_or(String::new(), |p| p.id.clone()));
        Card {
            id,
            file: String::new(),
            below: vec![],
            folder: false,
            picture: self.number(&whose),
            whose,
            stamp: Default::default(),
            notice: Some((n.id, n.came)),
            clip: None,
            voice: None,
            found: None,
        }
    }

    /// What a skin gets to see of them.
    pub fn noticed(&self, got: Noticed) -> Seen {
        let values = Record::from([
            ("count".into(), Val::Num(got.all.len() as f64)),
            ("fresh".into(), Val::Flag(got.fresh)),
        ]);
        let one = |n: &Notice| {
            let card = self.notice(n);
            let r = Record::from([
                ("id".into(), Val::Text(card.id.to_string())),
                ("app".into(), text(n.program.as_ref().map_or("", |p| &p.name))),
                ("title".into(), text(&n.title)),
                ("text".into(), text(&n.text)),
                ("time".into(), text(&n.time)),
            ]);
            (r, card)
        };
        let (list, cards) = got.all.iter().take(MOST_ENTRIES).map(one).unzip();
        (values, list, cards)
    }
}

impl App {
    /// Go to the program that sent a notification or asks something, if the person allows the skin to see them. Its window comes to the
    /// front, also when it is minimised or on another desktop, and the program hears which notification it was, so that it can
    /// show the very message. Without a window it is started.
    pub fn open_sender(&mut self, id: u64) {
        let s = &self.hub.sources;
        let card = s.cards().find(|c| c.id == id && (c.notice.is_some() || s.questions.has(id)));
        let notice = card.and_then(|c| c.notice).or_else(|| s.questions.notice(id));
        let Some(Whose::Program(program)) = card.map(|c| c.whose.clone()) else { return };
        if program.is_empty()
            || !self.desk.live.skin().asks.notifications
            || self.files.again(id, Instant::now())
            || !self.allowed()
        {
            return;
        }
        // Starting one that runs already would only give many of them another window, such as a browser.
        let Some(window) = self.window_of(&program) else {
            return self.open(&format!("shell:AppsFolder\\{program}"));
        };
        // A panel that closes now would take the keyboard away from it again.
        self.desk.typing.before = None;
        apps::show(window);
        // After that, because a program with several windows may choose another one of them.
        if let Some((n, came)) = notice {
            press_notice(n, came);
        }
    }

    /// Dismiss these, if the person allows the skin to. Only a click gets here.
    pub fn dismiss(&mut self, ids: &[u64]) {
        let cards = self.hub.sources.cards().filter(|c| ids.contains(&c.id));
        let all: Vec<u32> = cards.filter_map(|c| c.notice.map(|n| n.0)).collect();
        if !all.is_empty()
            && self.desk.live.skin().asks.controls.contains(&Control::Notifications)
            && self.allowed()
        {
            self.hub.sources.dismiss(all);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::is_file;
    use reshell_sources::Program;

    #[test]
    fn a_skin_sees_what_they_say_and_not_what_windows_calls_them() {
        let program = |name: &str| Some(Program { name: name.into(), id: format!("Id.Of.{name}") });
        let one = |id, program, time: &str| Notice {
            id,
            program,
            title: "Letter".into(),
            text: String::new(),
            time: time.into(),
            came: 0,
            buttons: vec![],
        };
        let all = vec![
            one(77, program("Mail"), "2026-12-27T12:30:05"),
            one(78, program("Mail"), "2026-12-27T12:20:00"),
            one(77, None, "2026-12-26T12:00:00"),
        ];
        let f = Files::default();
        let (values, list, cards) = f.noticed(Noticed { all: all.clone(), fresh: true });
        assert_eq!((&values["count"], &values["fresh"]), (&Val::Num(3.0), &Val::Flag(true)));
        assert_eq!((list[0]["app"].show(), &list[2]["app"]), ("Mail".into(), &Val::Nothing));
        assert_eq!((list[0]["title"].show(), &list[0]["text"]), ("Letter".into(), &Val::Nothing));
        assert!(!format!("{values:?}{list:?}").contains("Id.Of"));
        // They share the icon of their program, and each has a number of its own.
        assert_eq!(cards[0].picture, cards[1].picture);
        assert!(cards[0].id != cards[1].id && cards[0].id != cards[2].id);
        assert!(cards.iter().zip(&list).all(|(c, r)| is_file(c.id) && r["id"].show() == c.id.to_string()));
        assert_eq!(
            cards.iter().map(|c| c.notice.map(|n| n.0)).collect::<Vec<_>>(),
            [Some(77), Some(78), Some(77)]
        );
        // The number stays from one look to the next, and is another one after a new start.
        assert_eq!(f.noticed(Noticed { all: all.clone(), fresh: false }).2, cards);
        assert_ne!(Files::default().noticed(Noticed { all, fresh: false }).2[0].id, cards[0].id);
    }
}
