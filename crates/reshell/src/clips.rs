//! The texts in Windows' clipboard history that skins show: a number for each, putting one back on the clipboard, and taking
//! them out of the history.
//!
//! What was copied goes to a skin only with a yes of the person to just that. It is never written to the disk, nor into a
//! message or a picture of a skin, and is let go of when no panel shows it. What Windows calls an entry stays here.
use crate::app::App;
use crate::file_icons::Whose;
use crate::files::{Card, Files, Seen};
use crate::menu;
use reshell_skin::{MOST_ENTRIES, Record, Val};
use reshell_sources::Clip;

impl Files {
    /// What a skin gets to see of them.
    pub fn clipped(&self, got: Vec<Clip>) -> Seen {
        let values = Record::from([("count".into(), Val::Num(got.len() as f64))]);
        let one = |c: Clip| {
            let whose = Whose::Ending("txt".into());
            let card = Card {
                id: self.number(("clip", &c.id)),
                file: String::new(),
                folder: false,
                picture: self.number(&whose),
                whose,
                stamp: Default::default(),
                notice: None,
                clip: Some(c.id),
                found: None,
            };
            let r = Record::from([
                ("id".into(), Val::Text(card.id.to_string())),
                ("text".into(), Val::Text(c.text)),
                ("time".into(), if c.time.is_empty() { Val::Nothing } else { Val::Text(c.time) }),
            ]);
            (r, card)
        };
        let (list, cards) = got.into_iter().take(MOST_ENTRIES).map(one).unzip();
        (values, list, cards)
    }
}

impl App {
    /// Whether the person lets this skin show what they have copied. The first time that is a question.
    pub fn may_show_clips(&mut self) -> bool {
        // The skin was checked for this, but it costs nothing to be sure.
        if !self.desk.live.skin().clipboard {
            return false;
        }
        let name = &self.desk.live.skin().name;
        let answer = self.desk.permits.may_show_clips(self.control.0, name);
        self.news_for_panel = true;
        match answer {
            Ok(allowed) => {
                self.desk.answered_clips(Some(allowed));
                allowed
            }
            // That is no answer of the person, so what they said before still counts.
            Err(e) => {
                self.desk.vain = true;
                menu::tell(self.control.0, &e);
                false
            }
        }
    }

    fn clips_of(&self, ids: &[u64]) -> Vec<String> {
        self.hub.sources.cards().filter(|c| ids.contains(&c.id)).filter_map(|c| c.clip.clone()).collect()
    }

    /// Put this one on the clipboard again. Only a click gets here, as with the next two.
    pub fn put_back_clip(&mut self, id: u64) {
        let clip = self.clips_of(&[id]).pop();
        if let Some(c) = clip.filter(|_| self.may_show_clips()) {
            self.hub.sources.clips.put_back(c);
        }
    }

    pub fn remove_clips(&mut self, ids: &[u64]) {
        let all = self.clips_of(ids);
        if !all.is_empty() && self.may_show_clips() {
            self.hub.sources.clips.remove(all);
        }
    }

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

    #[test]
    fn a_skin_sees_the_text_and_not_what_windows_calls_it() {
        let one = |id: &str, text: &str| Clip {
            id: format!("Id-Of-{id}"),
            text: text.into(),
            time: "2026-12-28T12:30:05".into(),
        };
        let all = vec![one("a", "Bread\nApples"), one("b", "Bread\nApples")];
        let f = Files::default();
        let (values, list, cards) = f.clipped(all.clone());
        assert_eq!((&values["count"], list[0]["text"].show()), (&Val::Num(2.0), "Bread\nApples".into()));
        assert!(!format!("{values:?}{list:?}").contains("Id-Of"));
        assert!(cards.iter().zip(&list).all(|(c, r)| is_file(c.id) && r["id"].show() == c.id.to_string()));
        assert!(cards[0].id != cards[1].id && cards[0].picture == cards[1].picture);
        assert_eq!(cards[1].clip.as_deref(), Some("Id-Of-b"));
        // The number stays from one look to the next, and is another one after a new start.
        assert_eq!(f.clipped(all.clone()).2, cards);
        assert_ne!(Files::default().clipped(all).2[0].id, cards[0].id);
    }
}
