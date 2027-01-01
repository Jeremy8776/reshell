//! What was copied, as skins show it: a number for each, the pictures, the texts that are pinned, putting one back on the
//! clipboard, and taking them out of the history.
//!
//! What was copied goes to a skin only with a yes of the person to just that, and a picture or a pinned text only to one that
//! has asked for those too. It is never in a message or a picture of a skin, and is let go of when no panel shows it. Only what
//! the person pins is written to the disk, see `pins.rs`. What Windows calls an entry stays here.
use crate::app::App;
use crate::clipboard;
use crate::file_icons::Whose;
use crate::files::{Card, Files, Seen, Taken};
use crate::menu;
use crate::permit::Wish;
use crate::pins::Pin;
use crate::wanted::About;
use reshell_skin::{Copied, MOST_ENTRIES, Record, Val};
use reshell_sources::{Clip, ClipNews};
use smooth_compose::Bitmap;

/// What is pinned first, as in the list of Windows, and what was copied after it. Neither twice.
struct Entry<'a> {
    clip: &'a Clip,
    pinned: bool,
}

impl Files {
    /// The number of the picture of this one.
    fn copied_picture(&self, c: &Clip) -> u64 {
        self.number(("copied", &c.id))
    }

    fn clip_card(&self, e: &Entry) -> Card {
        let picture = e.clip.picture.is_some();
        let whose = Whose::Ending(if picture { "png" } else { "txt" }.into());
        Card {
            id: if e.pinned { self.number(("pin", &e.clip.text)) } else { self.number(("clip", &e.clip.id)) },
            file: String::new(),
            below: vec![],
            folder: false,
            picture: if picture { self.copied_picture(e.clip) } else { self.number(&whose) },
            whose,
            stamp: Default::default(),
            notice: None,
            clip: Some(if e.pinned { Taken::Pin } else { Taken::History(e.clip.id.clone()) }),
            voice: None,
            found: None,
        }
    }

    /// What a skin with leave for this much gets to see of them. `pins` are as a list shows them.
    pub fn clipped(&self, more: Copied, got: &[Clip], pins: &[Clip], round: u32) -> Seen {
        let pins = if more.pins { pins } else { &[] };
        let fits = |c: &&Clip| {
            if c.picture.is_some() { more.pictures } else { pins.iter().all(|p| p.text != c.text) }
        };
        let all = pins.iter().map(|clip| Entry { clip, pinned: true });
        let all = all.chain(got.iter().filter(fits).map(|clip| Entry { clip, pinned: false }));
        let one = |e: Entry| {
            let (c, card) = (e.clip, self.clip_card(&e));
            let side = |n: fn(&reshell_sources::Shrunk) -> u32| {
                c.picture.as_ref().map_or(Val::Nothing, |p| Val::Num(n(p).into()))
            };
            let text = |t: &str| if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) };
            let r = Record::from([
                ("id".into(), Val::Text(card.id.to_string())),
                ("text".into(), text(&c.text)),
                ("time".into(), text(&c.time)),
                (
                    "picture".into(),
                    if c.picture.is_some() { Val::Picture(card.picture, round) } else { Val::Nothing },
                ),
                ("width".into(), side(|p| p.wide)),
                ("height".into(), side(|p| p.high)),
                ("pinned".into(), Val::Flag(e.pinned)),
            ]);
            (r, card)
        };
        let (list, cards): (Vec<Record>, Vec<Card>) = all.take(MOST_ENTRIES).map(one).unzip();
        let values = Record::from([("count".into(), Val::Num(list.len() as f64))]);
        (values, list, cards)
    }
}

/// As it stands in a list.
fn shown(p: &Pin) -> Clip {
    Clip { text: p.shown(), time: p.time.clone(), ..Clip::default() }
}

impl App {
    pub fn clip_news(&mut self, n: ClipNews) {
        // Said when nobody shows them any more.
        if self.hub.sources.wanted.clips.is_empty() {
            return;
        }
        match n {
            ClipNews::All(a) => {
                self.pins.seen = Some(a);
                self.tell_clips();
            }
            ClipNews::Whole(c) => {
                let done = self.pins.add(Pin { text: c.text, time: c.time });
                self.pins_changed(done);
            }
        }
    }

    /// Each skin gets what it has leave for.
    fn tell_clips(&mut self) {
        let Some(seen) = self.pins.seen.take() else { return };
        for more in self.hub.sources.wanted.clips.clone() {
            // Only now: whatever no entry of a source has is forgotten with the news of each of them.
            if more.pictures {
                self.take_pictures(seen.iter().flatten());
            }
            let pins: Vec<Clip> =
                if more.pins { self.pins.all().iter().map(shown).collect() } else { vec![] };
            let got = seen
                .as_ref()
                .map(|a| self.files.clipped(more, a, &pins, self.pins.round))
                .map_err(String::clone);
            self.learnt(About::Clips(more), got);
        }
        self.pins.seen = Some(seen);
    }

    fn take_pictures<'a>(&mut self, all: impl Iterator<Item = &'a Clip>) {
        for c in all {
            let id = self.files.copied_picture(c);
            if let Some(p) = c.picture.as_ref().filter(|_| !self.pictures.contains_key(&id)) {
                self.pictures.insert(id, (self.pins.round, Bitmap::new(p.w, p.h, p.bgra.clone())));
                self.files.has_picture(id);
            }
        }
    }

    fn pins_changed(&mut self, done: Result<(), String>) {
        match done {
            Ok(()) => self.tell_clips(),
            Err(e) => menu::tell(self.control.0, &e),
        }
    }

    /// Whether the person lets this skin show what they have copied. The first time that is a question.
    pub fn may_show_clips(&mut self) -> bool {
        // The skin was checked for this, but it costs nothing to be sure.
        let more = self.desk.live.skin().clipboard;
        more.is_some_and(|c| self.may(Wish::Clips(c), false))
    }

    /// Those with these numbers: what Windows calls them, and the numbers of the pinned ones.
    fn clips_of(&self, ids: &[u64]) -> (Vec<String>, Vec<u64>) {
        let (mut history, mut pins) = (vec![], vec![]);
        // More than one skin can show the same one.
        for c in self.hub.sources.cards().filter(|c| ids.contains(&c.id)) {
            match &c.clip {
                Some(Taken::History(id)) if !history.contains(id) => history.push(id.clone()),
                Some(Taken::Pin) if !pins.contains(&c.id) => pins.push(c.id),
                _ => {}
            }
        }
        (history, pins)
    }

    fn is_pin(&self, p: &Pin, ids: &[u64]) -> bool {
        ids.contains(&self.files.number(("pin", &p.shown())))
    }

    /// Put this one on the clipboard again. Only a click gets here, as with the next three.
    pub fn put_back_clip(&mut self, id: u64) {
        let (mut history, pins) = self.clips_of(&[id]);
        if history.is_empty() && pins.is_empty() || !self.may_show_clips() {
            return;
        }
        if let Some(c) = history.pop() {
            return self.hub.sources.clips.put_back(c);
        }
        let all = self.pins.all().to_vec();
        if let Some(p) = all.iter().find(|p| self.is_pin(p, &pins))
            && !clipboard::put(self.control.0, &p.text)
        {
            menu::tell(self.control.0, "Another program is using the clipboard. Try it again.");
        }
    }

    /// Pin this text, or let it go again. Its whole text comes a moment later, because only a part of a long one is shown.
    pub fn pin_clip(&mut self, id: u64) {
        let (mut history, pins) = self.clips_of(&[id]);
        let may = self.desk.live.skin().clipboard.is_some_and(|c| c.pins);
        if !may || history.is_empty() && pins.is_empty() || !self.may_show_clips() {
            return;
        }
        match history.pop() {
            Some(c) => self.hub.sources.clips.whole(c),
            None => self.unpin(&pins),
        }
    }

    fn unpin(&mut self, pins: &[u64]) {
        let all = self.pins.all().to_vec();
        let gone: Vec<&Pin> = all.iter().filter(|p| self.is_pin(p, pins)).collect();
        let done = self.pins.drop_if(|p| gone.contains(&p));
        self.pins_changed(done);
    }

    pub fn remove_clips(&mut self, ids: &[u64]) {
        let (mut history, pins) = self.clips_of(ids);
        if history.is_empty() && pins.is_empty() || !self.may_show_clips() {
            return;
        }
        if !pins.is_empty() {
            // The same text in the history was not shown beside it, and would come up now.
            let texts: Vec<String> =
                self.pins.all().to_vec().iter().filter(|p| self.is_pin(p, &pins)).map(Pin::shown).collect();
            let same = self.pins.seen.iter().flatten().flatten().filter(|c| texts.contains(&c.text));
            history.extend(same.map(|c| c.id.clone()));
            self.unpin(&pins);
        }
        if !history.is_empty() {
            self.hub.sources.clips.remove(history);
        }
    }

    /// What is pinned stays, in Windows' own history and here.
    pub fn clear_clips(&mut self) {
        if self.may_show_clips() {
            self.hub.sources.clips.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::is_file;
    use reshell_sources::Shrunk;
    use std::sync::Arc;

    const TEXTS: Copied = Copied { pictures: false, pins: false };
    const ALL: Copied = Copied { pictures: true, pins: true };

    fn one(id: &str, text: &str) -> Clip {
        Clip {
            id: format!("Id-Of-{id}"),
            text: text.into(),
            time: "2026-12-28T12:30:05".into(),
            ..Clip::default()
        }
    }

    #[test]
    fn a_skin_sees_the_text_and_not_what_windows_calls_it() {
        let all = [one("a", "Bread\nApples"), one("b", "Bread\nApples")];
        let f = Files::default();
        let (values, list, cards) = f.clipped(TEXTS, &all, &[], 0);
        assert_eq!((&values["count"], list[0]["text"].show()), (&Val::Num(2.0), "Bread\nApples".into()));
        assert!(!format!("{values:?}{list:?}").contains("Id-Of"));
        assert!(cards.iter().zip(&list).all(|(c, r)| is_file(c.id) && r["id"].show() == c.id.to_string()));
        assert!(cards[0].id != cards[1].id && cards[0].picture == cards[1].picture);
        assert_eq!(cards[1].clip, Some(Taken::History("Id-Of-b".into())));
        // The number stays from one look to the next, and is another one after a new start.
        assert_eq!(f.clipped(TEXTS, &all, &[], 0).2, cards);
        assert_ne!(Files::default().clipped(TEXTS, &all, &[], 0).2[0].id, cards[0].id);
    }

    #[test]
    fn pictures_and_pins_are_only_for_a_skin_that_has_leave_for_them() {
        let picture = Shrunk { wide: 2560, high: 1440, ..Default::default() };
        let picture = Clip { picture: Some(Arc::new(picture)), ..one("p", "") };
        let all = [one("a", "Bread"), picture, one("b", "Harbour Lane")];
        let pins = [Clip { id: String::new(), ..one("", "Harbour Lane") }];
        let f = Files::default();
        let texts =
            |more| f.clipped(more, &all, &pins, 3).1.iter().map(|r| r["text"].show()).collect::<Vec<_>>();
        assert_eq!(texts(TEXTS), ["Bread", "Harbour Lane"]);
        let (_, list, cards) = f.clipped(ALL, &all, &pins, 3);
        // What is pinned comes first, and not a second time.
        assert_eq!(list.len(), 3);
        assert!(
            list[0]["pinned"].holds()
                && list[0]["text"].show() == "Harbour Lane"
                && !list[1]["pinned"].holds()
        );
        assert_eq!(
            (cards[0].clip.clone(), cards[0].id),
            (Some(Taken::Pin), f.number(("pin", "Harbour Lane")))
        );
        assert_eq!(
            (&list[2]["picture"], &list[2]["width"]),
            (&Val::Picture(cards[2].picture, 3), &Val::Num(2560.0))
        );
        assert!(is_file(cards[2].picture) && !list[1]["picture"].holds());
    }
}
