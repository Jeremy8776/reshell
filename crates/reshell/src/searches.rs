//! The files that a search in a skin has found: what the skin gets to see of each, the question to the person, and opening one.
//!
//! Where a file is stays here. The skin sees its name and the name of the folder that it is in.
use crate::app::App;
use crate::files::{Files, Seen, called, record};
use crate::menu;
use reshell_skin::{Answer, FileUse, Origin, Record, Val};
use reshell_sources::Hits;
use std::time::Instant;

fn values(count: usize, busy: bool, whole: bool, idle: bool) -> Record {
    Record::from([
        ("count".into(), Val::Num(count as f64)),
        ("busy".into(), Val::Flag(busy)),
        ("whole".into(), Val::Flag(whole)),
        ("idle".into(), Val::Flag(idle)),
    ])
}

/// While too little is typed.
pub fn idle() -> Answer {
    Answer { values: values(0, false, false, true), known: true, ..Default::default() }
}

/// While there is no answer to new letters: what was found for those before, or nothing yet.
pub fn begun(before: Option<&Answer>) -> Answer {
    let mut a = before.cloned().unwrap_or_default();
    a.values = values(a.list.len(), true, false, false);
    (a.known, a.failed) = (true, None);
    a
}

impl Files {
    /// What a skin gets to see of them.
    pub fn found(&self, got: Hits) -> Seen {
        let one = |h: &reshell_sources::Hit| {
            let mut card = self.card(&h.root, &h.inside, &h.item);
            let mut r = record(&h.item, &card);
            r.insert("folder".into(), Val::Text(called(&h.root, &h.inside).into()));
            card.found = Some((h.root.clone(), h.inside.clone()));
            (r, card)
        };
        let (list, cards) = got.hits.iter().map(one).unzip();
        (values(got.hits.len(), got.busy, got.whole, false), list, cards)
    }
}

impl App {
    /// Whether the person lets this skin look for files. The first time that is a question.
    pub fn may_search(&mut self) -> bool {
        let skin = self.desk.live.skin();
        // The skin was checked for this, but it costs nothing to be sure.
        if skin.search.is_empty() {
            return false;
        }
        let answer = self.desk.permits.may_search(self.control.0, &skin.name, &skin.search);
        self.news_for_panel = true;
        match answer {
            Ok(allowed) => {
                self.desk.answered_search(Some(allowed));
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

    /// Open, show or copy one that was clicked.
    pub fn use_found(&mut self, id: u64, how: FileUse) {
        let card = self.hub.sources.cards().find(|c| c.id == id && c.found.is_some());
        let Some((file, Some((root, inside)))) = card.map(|c| (c.file.clone(), c.found.clone())) else {
            return;
        };
        // Another skin may look in other folders.
        let its = |o: &Origin| matches!(o, Origin::Search { folders, .. } if folders.contains(&root));
        if !self.desk.live.skin().feeds.iter().any(|f| its(&f.from))
            || how != FileUse::Copy && self.files.again(id, Instant::now())
            || !self.may_search()
        {
            return;
        }
        self.hand_over(how, root, inside, file, vec![]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::is_file;
    use reshell_sources::{Hit, Item, Kind, Stamp};

    fn hit(inside: &[&str], file: &str) -> Hit {
        let item = Item {
            file: file.into(),
            kind: Kind::File,
            ending: "txt".into(),
            size: Some(5),
            changed: "2026-12-28T12:30:05".into(),
            online: false,
            dressed: false,
            stamp: Stamp::new(1, 2),
            disk: None,
        };
        Hit {
            root: r"D:\Private\Papers".into(),
            inside: inside.iter().map(|s| s.to_string()).collect(),
            item,
        }
    }

    #[test]
    fn a_skin_sees_the_folder_and_not_the_way_to_it() {
        let f = Files::default();
        let hits = vec![hit(&[], "a.txt"), hit(&["Letters", "2026"], "a.txt")];
        let (values, list, cards) = f.found(Hits { hits, busy: true, whole: false });
        assert_eq!([&values["count"], &values["busy"]], [&Val::Num(2.0), &Val::Flag(true)]);
        assert_eq!([list[0]["folder"].show(), list[1]["folder"].show()], ["Papers", "2026"]);
        let told = format!("{values:?}{list:?}");
        assert!(!told.contains("Private") && !told.contains("Letters"));
        assert!(cards.iter().zip(&list).all(|(c, r)| is_file(c.id) && r["id"].show() == c.id.to_string()));
        assert_ne!(cards[0].id, cards[1].id, "the same name in two folders is two files");
        assert_eq!(cards[1].found.as_ref().unwrap().1, ["Letters", "2026"]);
    }

    #[test]
    fn what_was_found_before_stays_until_there_is_an_answer() {
        let old = Answer { list: vec![Record::new()], failed: Some("no".into()), known: true, ..idle() };
        let a = begun(Some(&old));
        assert_eq!((a.list.len(), &a.values["busy"], a.failed), (1, &Val::Flag(true), None));
        let first = begun(None);
        assert!(first.known && first.list.is_empty() && first.values["busy"] == Val::Flag(true));
        assert_eq!(first.values["idle"], Val::Flag(false));
    }
}
