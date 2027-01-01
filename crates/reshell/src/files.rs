//! The files that skins show in their lists: a number for each, its icon, opening it, and the leave of the person to show
//! any of them.
//!
//! What a skin gets to see is a name and a number. The path stays here. The numbers are others each time Reshell starts, so
//! nothing can be learned from one.
use crate::app::App;
use crate::desk::Desk;
use crate::events::Image;
use crate::file_icons::{Whose, dressed};
use crate::permit::Wish;
use crate::use_file;
use reshell_skin::{FileUse, Origin, Record, Val, within};
use reshell_sources::{COMPUTER, Item, Kind, Listing, Look, Stamp, is_bin, is_far, path_of, written};
use smooth_compose::Bitmap;
use std::collections::{BTreeSet, HashSet};
use std::hash::{BuildHasher, Hash, RandomState};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

/// Tells files, notifications, copied texts and their pictures from windows, programs, the icons beside the clock and covers.
pub const FILE: u64 = 1 << 60;

pub fn is_file(id: u64) -> bool {
    id >> 60 == 1
}

#[derive(Default)]
pub struct Files {
    random: RandomState,
    /// The pictures that have been asked for.
    asked: BTreeSet<u64>,
    /// There are new ones, and the skins do not know yet.
    pub news: bool,
    /// The file that was opened last.
    opened: Option<(u64, Instant)>,
    /// The entry of a list that was clicked last, where it takes two clicks to open it.
    clicked: Option<(String, Instant)>,
}

/// Where a copied text or picture is.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// In Windows' history, which calls it this.
    History(String),
    /// It is pinned, so Reshell has it. The number of the card says which one it is.
    Pin,
}

/// What Reshell knows about a file, a notification, a copied text or a sound and the skin does not.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: u64,
    pub file: String,
    /// The way to it from the folder that is shown.
    pub below: Vec<String>,
    pub folder: bool,
    /// Tells it from another one that gets its name later.
    pub stamp: Stamp,
    /// The number of its picture. Files of one kind share theirs.
    pub picture: u64,
    pub whose: Whose,
    /// What Windows calls it, and when it came, when it is a notification.
    pub notice: Option<(u32, i64)>,
    /// And when it is a copied text.
    pub clip: Option<Taken>,
    /// The file of a program that plays something, or what Windows calls a device for sound.
    pub voice: Option<String>,
    /// Where it is, when a search has found it: the allowed folder, and the way down from there.
    pub found: Option<(String, Vec<String>)>,
}

/// What a skin gets to see of a folder or of the notifications: the values, the entries, and what each of them stands for.
pub type Seen = (Record, Vec<Record>, Vec<Card>);

impl Files {
    pub fn number(&self, of: impl Hash) -> u64 {
        self.random.hash_one(of) >> 4 | FILE
    }

    /// The picture with this number is there. No icon is asked for in its place.
    pub fn has_picture(&mut self, id: u64) {
        self.asked.insert(id);
    }

    /// Whether this is the second half of a double click, which would open it twice.
    pub fn again(&mut self, id: u64, now: Instant) -> bool {
        let within = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let last = self.opened.replace((id, now));
        last.is_some_and(|(l, t)| l == id && now.duration_since(t) < within)
    }

    /// Whether this click on an entry is the second of a double click. A third one begins anew.
    pub fn twice(&mut self, entry: &str, now: Instant) -> bool {
        let within = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let last = self.clicked.take();
        let second = last.is_some_and(|(l, t)| l == entry && now.duration_since(t) < within);
        if !second {
            self.clicked = Some((entry.into(), now));
        }
        second
    }

    pub fn card(&self, root: &str, inside: &[String], i: &Item) -> Card {
        let folder = i.kind == Kind::Folder;
        // To look into one that is only online would fetch it.
        let whose = if !i.online && (i.dressed || !folder && dressed(&i.ending)) {
            Whose::Own {
                root: root.into(),
                inside: inside.into(),
                file: i.file.clone(),
                changed: i.changed.clone(),
                folder,
                ending: i.ending.clone(),
            }
        } else if i.size.is_none() {
            Whose::Folder
        } else {
            Whose::Ending(i.ending.clone())
        };
        let id = self.number((root, inside, &i.file));
        Card {
            id,
            file: i.file.clone(),
            below: vec![],
            folder,
            stamp: i.stamp,
            picture: self.number(&whose),
            whose,
            notice: None,
            clip: None,
            voice: None,
            found: None,
        }
    }

    /// The same for something on another computer. Nothing is asked there for its picture, because that could take long and hold
    /// up the others.
    fn far_card(&self, root: &str, inside: &[String], i: &Item) -> Card {
        let whose = if i.kind == Kind::Folder { Whose::Folder } else { Whose::Ending(i.ending.clone()) };
        let plain = Item { online: true, ..i.clone() };
        Card { picture: self.number(&whose), whose, ..self.card(root, inside, &plain) }
    }

    pub fn seen(&self, l: &Look, got: Listing) -> Seen {
        let (far, bin) = (l.is_far(), is_bin(&l.root, &l.inside));
        let one = |i: &Item| {
            let inside = [&l.inside[..], &i.below].concat();
            let its = if far || i.disk.is_some() && is_far(std::slice::from_ref(&i.file)) {
                self.far_card(&l.root, &inside, i)
            } else {
                self.card(&l.root, &inside, i)
            };
            // Nobody can go into a folder that is in the Recycle Bin.
            Card { below: i.below.clone(), folder: its.folder && !bin, ..its }
        };
        let cards: Vec<Card> = got.items.iter().map(one).collect();
        let mut list: Vec<Record> = got.items.iter().zip(&cards).map(|(i, c)| record(i, c)).collect();
        let mut from = 0;
        for all in got.items.chunk_by(|a, b| a.group == b.group) {
            for (r, i) in list[from..].iter_mut().zip(all) {
                r.insert("folder".into(), text(&i.below.join("\\")));
                r.insert("group".into(), text(i.group));
                r.insert("group_count".into(), Val::Num(all.len() as f64));
            }
            from += all.len();
        }
        let values = [
            ("here".into(), text(called(&l.root, &l.inside))),
            ("depth".into(), Val::Num(l.inside.len() as f64)),
            ("count".into(), Val::Num(got.items.len() as f64)),
            ("more".into(), Val::Num(got.more as f64)),
            ("busy".into(), Val::Flag(got.busy)),
            ("whole".into(), Val::Flag(!got.busy && !got.cut && got.more == 0)),
            ("deep".into(), Val::Flag(l.deep)),
        ];
        let mut values = Record::from(values);
        if l.root == COMPUTER {
            values.insert("path".into(), text(&written(&l.inside)));
        }
        (values, list, cards)
    }
}

fn text(t: &str) -> Val {
    if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) }
}

/// What a skin gets to see of a file.
pub fn record(i: &Item, c: &Card) -> Record {
    let kind = match i.kind {
        _ if i.disk.is_some() => "disk",
        Kind::Folder => "folder",
        Kind::File => "file",
        Kind::Link => "link",
    };
    let mut r = Record::from([
        ("id".into(), Val::Text(c.id.to_string())),
        ("name".into(), text(i.name())),
        ("short".into(), text(i.short())),
        ("kind".into(), text(kind)),
        ("ending".into(), text(&i.ending)),
        ("size".into(), i.size.map_or(Val::Nothing, |n| Val::Num(n as f64))),
        ("changed".into(), text(&i.changed)),
        ("hidden".into(), Val::Flag(i.hidden)),
        ("online".into(), Val::Flag(i.online)),
    ]);
    if let Some(b) = &i.binned {
        r.insert("from".into(), text(&b.from));
    }
    if let (Some(d), Some(all)) = (&i.disk, i.size.filter(|n| *n > 0)) {
        r.insert("free".into(), Val::Num(d.free as f64));
        r.insert("used".into(), Val::Num(1.0 - d.free.min(all) as f64 / all as f64));
    }
    r
}

/// Of a path only the last name. A whole disk is called after its letter.
pub fn called<'a>(root: &'a str, inside: &'a [String]) -> &'a str {
    let root = root.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default();
    inside.last().map_or(root, String::as_str)
}

impl Desk {
    /// What the person has said about everything that this skin asks for now. `None`: nothing yet.
    pub fn answered(&mut self, allowed: Option<bool>) {
        self.vain = false;
        if std::mem::replace(&mut self.leave, allowed) != allowed {
            self.changed |= self.shown;
        }
        self.forget_secrets();
    }
    /// And about showing what they have copied.
    pub fn answered_clips(&mut self, allowed: Option<bool>) {
        if std::mem::replace(&mut self.clips, allowed) != allowed {
            self.changed |= self.shown;
        }
        self.forget_secrets();
    }
    /// And about looking for files.
    pub fn answered_search(&mut self, allowed: Option<bool>) {
        if std::mem::replace(&mut self.search, allowed) != allowed {
            self.changed |= self.shown;
        }
        self.forget_secrets();
    }
    /// The person has said this. Of changing files nothing is known here: `permits` is asked each time.
    pub fn heard(&mut self, wish: &Wish, allowed: bool) {
        match wish {
            // It may ask for something else by now.
            Wish::Skin(asks) if *asks == self.live.skin().asks => self.answered(Some(allowed)),
            Wish::Search(folders) if *folders == self.live.skin().search => {
                self.answered_search(Some(allowed))
            }
            Wish::Clips(c) if Some(*c) == self.live.skin().clipboard => self.answered_clips(Some(allowed)),
            Wish::Clips(_)
            | Wish::Skin(_)
            | Wish::Search(_)
            | Wish::Change(_)
            | Wish::Server(_)
            | Wish::Helper(_) => {}
        }
    }
    /// Whether it makes sense to ask about this before the skin does. Not while it waits for something to be filled in.
    pub fn can_be_asked(&self, wish: &Wish) -> bool {
        let chosen = |f: &String| !f.starts_with("{ask.");
        match wish {
            Wish::Skin(asks) => asks.folders.iter().chain(&asks.web).all(chosen) && self.can_read(),
            Wish::Search(folders) => folders.iter().all(chosen),
            Wish::Change(f) => chosen(f),
            Wish::Clips(_) | Wish::Server(_) | Wish::Helper(_) => true,
        }
    }
    /// Whether the skin may be told what this source says.
    pub fn may_see(&self, from: &Origin) -> bool {
        match from {
            Origin::Clips(_) => self.clips == Some(true),
            Origin::Search { .. } => self.search == Some(true),
            f => !f.private() || self.leave == Some(true),
        }
    }
    /// What it was told stays with it only as long as it may know.
    fn forget_secrets(&mut self) {
        let feeds = self.live.skin().feeds.iter();
        let secret: Vec<String> = feeds.filter(|f| !self.may_see(&f.from)).map(|f| f.name.clone()).collect();
        secret.iter().for_each(|f| self.session.forget(f));
    }
    /// Whether to ask the person about its folders, notifications, web addresses or windows without a click. Not while
    /// everything that it would read waits for something to be filled in: nobody knows yet whether it will ever be.
    fn asks_by_itself(&self) -> bool {
        let asks = &self.live.skin().asks;
        let shows = !asks.folders.is_empty() || !asks.items.is_empty();
        let reads = shows || asks.notifications || !asks.web.is_empty() || !asks.helpers.is_empty();
        self.leave.is_none() && !self.vain && (reads && self.can_read() || asks.windows)
    }
    /// Something that it would read is ready, or it reads nothing.
    fn can_read(&self) -> bool {
        // What was copied and a search have questions of their own.
        let other = |f: &Origin| matches!(f, Origin::Clips(_) | Origin::Search { .. });
        let its = || self.live.skin().feeds.iter().filter(|f| f.from.private() && !other(&f.from));
        its().next().is_none() || its().any(|f| self.ready(f))
    }
    pub fn asks_for_clips(&self) -> bool {
        self.live.skin().clipboard.is_some() && self.clips.is_none() && !self.vain
    }
    pub fn asks_for_search(&self) -> bool {
        let skin = self.live.skin();
        let ready = skin.feeds.iter().any(|f| matches!(f.from, Origin::Search { .. }) && self.ready(f));
        ready && self.search.is_none() && !self.vain
    }
}

impl App {
    /// A skin that shows files, notifications or something from the web, or arranges windows, asks for the leave of the person as soon as it is there. Everything else that it wants to
    /// do waits for a click.
    pub fn ask_by_itself(&mut self) {
        // To arrange windows it needs no panel of its own.
        let there = self.desk.visible() || self.desk.shown && self.desk.live.skin().asks.windows;
        if self.desk.asks_by_itself() && there {
            self.allowed_by(true);
        }
        if self.desk.asks_for_clips()
            && self.desk.visible()
            && let Some(c) = self.desk.live.skin().clipboard
        {
            self.may(Wish::Clips(c), true);
        }
        if self.desk.asks_for_search() && self.desk.visible() {
            let folders = self.desk.live.skin().search.clone();
            self.may(Wish::Search(folders), true);
        }
        if self.desk.visible() {
            for w in self.unasked_helpers() {
                self.may(w, true);
            }
        }
    }

    /// Open, show or copy a file that was clicked, if the person allows the skin to.
    pub fn use_file(
        &mut self,
        feed: &str,
        place: Vec<String>,
        file: String,
        more: Vec<(Vec<String>, String)>,
        how: FileUse,
    ) {
        let skin = self.desk.live.skin();
        let Some(Origin::Folder { folder, .. }) = skin.feed(feed).map(|f| &f.from) else { return };
        let root = folder.clone();
        // The skin was checked for this, but it costs nothing to be sure.
        if !skin.asks.folders.contains(&root)
            || !how.quiet()
                && self.files.again(self.files.number((&root[..], &place[..], &file)), Instant::now())
            || !self.allowed()
        {
            return;
        }
        self.hand_over(how, root, place, file, more);
    }

    /// The person has said yes, and this is where it is.
    pub fn hand_over(
        &mut self,
        how: FileUse,
        root: String,
        place: Vec<String>,
        file: String,
        more: Vec<(Vec<String>, String)>,
    ) {
        if is_bin(&root, &place) && !matches!(how, FileUse::Properties) {
            self.handover = None;
            return crate::menu::tell(self.control.0, "This is in the Recycle Bin. Put it back first.");
        }
        if !how.quiet() {
            self.expect_window();
        }
        if self.desk.permits.not_too_often() {
            // Explorer stays the way out of the window that opens in its place.
            if how == FileUse::Show && crate::explorer::panel(self.desk.live.skin()).is_some() {
                crate::explorer::spare_next();
            }
            let at = self.clicked_at();
            use_file::use_file(how, at, move || {
                let first = path_of(&root, &place, &file)?;
                // One of the others may have gone meanwhile.
                Ok([first]
                    .into_iter()
                    .chain(more.iter().filter_map(|f| path_of(&root, &f.0, &f.1).ok()))
                    .collect())
            });
        } else {
            self.handover = None;
        }
    }

    /// Where on the desktop the person has clicked, or the part that the keyboard is at.
    fn clicked_at(&self) -> (i32, i32) {
        let s = &self.desk.session;
        let Some(key) = s.at.as_ref().or(s.hover.as_ref()) else { return crate::hand::cursor() };
        let its = self.desk.views.iter().find(|v| within(key, &v.key));
        let Some((v, scene)) = its.and_then(|v| Some((v, v.scene.as_ref()?))) else {
            return crate::hand::cursor();
        };
        // With the mouse it is where the mouse is, and with a key in the middle of the part.
        let part = s.at.as_ref().and_then(|k| scene.body.find(k)).map(|n| (n.touch.cx(), n.touch.cy()));
        v.screen.to_desktop(part.unwrap_or(s.mouse))
    }

    /// Ask for the icons of the files that are on the screen.
    pub fn ask_file_icons(&mut self) {
        let mut seen = HashSet::new();
        for s in self.desk.views.iter().filter_map(|v| v.scene.as_ref()) {
            s.body.walk(&mut |n| seen.extend(n.app.filter(|id| is_file(*id))));
        }
        if seen.is_empty() {
            return;
        }
        let new =
            self.hub.sources.cards().filter(|c| seen.contains(&c.id) && self.files.asked.insert(c.picture));
        let new: Vec<&Card> = new.collect();
        // From the bottom up, because the latest is read first.
        new.into_iter().rev().for_each(|c| self.icons.file(c.picture, c.whose.clone()));
    }

    pub fn file_icon(&mut self, id: u64, image: Option<Image>) {
        // Nobody shows it any more, or there is none.
        let Some(i) = image.filter(|_| self.files.asked.contains(&id)) else { return };
        self.pictures.insert(id, (0, Bitmap::new(i.w, i.h, i.bgra)));
        self.files.news = true;
        self.count_file_icons();
    }

    fn count_file_icons(&mut self) {
        let there = self.files.asked.iter().filter(|id| self.pictures.contains_key(id));
        self.thumbs.icons(there.copied().collect());
    }

    /// Let go of the pictures of files that are no longer known.
    pub fn forget_file_icons(&mut self) {
        let mut known: HashSet<u64> = self.hub.sources.cards().map(|c| c.picture).collect();
        known.extend(self.desks().flat_map(|d| &d.session.sights));
        self.files.asked.retain(|id| known.contains(id));
        let thumbs = &self.thumbs;
        self.pictures.retain(|id, _| !is_file(*id) || known.contains(id) || thumbs.holds(*id));
        self.count_file_icons();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::Answer;
    use reshell_sources::Sort;
    use std::path::PathBuf;
    use std::rc::Rc;

    fn item(file: &str, kind: Kind) -> Item {
        let ending = file.rsplit_once('.').map_or("", |e| e.1);
        Item {
            file: file.into(),
            kind,
            ending: ending.into(),
            size: (kind != Kind::Folder).then_some(5),
            changed: "2026-12-27T12:30:05".into(),
            online: false,
            hidden: false,
            dressed: false,
            stamp: Stamp::new(1, 2),
            disk: None,
            ..Default::default()
        }
    }
    fn look(inside: &[&str]) -> Look {
        let inside = inside.iter().map(|s| s.to_string()).collect();
        Look {
            root: r"D:\My Photos".into(),
            inside,
            sort: Sort::Name,
            turned: false,
            only: vec![],
            hidden: false,
            ..Default::default()
        }
    }

    #[test]
    fn a_skin_sees_names_and_no_paths() {
        let all = vec![item("in", Kind::Folder), item("a.txt", Kind::File), item("Game.lnk", Kind::Link)];
        let f = Files::default();
        let (values, list, cards) =
            f.seen(&look(&["2026"]), Listing { items: all.clone(), more: 7, ..Default::default() });
        assert_eq!((&values["here"], &values["more"]), (&Val::Text("2026".into()), &Val::Num(7.0)));
        assert_eq!(values["depth"], Val::Num(1.0));
        let name = |i: usize| list[i]["name"].show();
        assert_eq!([name(0), name(1), name(2)], ["in", "a.txt", "Game"]);
        assert_eq!((&list[0]["size"], &list[0]["kind"]), (&Val::Nothing, &Val::Text("folder".into())));
        assert!(!format!("{values:?}{list:?}").contains("Photos"));
        assert!(cards.iter().zip(&list).all(|(c, r)| is_file(c.id) && r["id"].show() == c.id.to_string()));
        assert_eq!(cards[2].file, "Game.lnk");
        let here = |root: &str| {
            let l = Look { root: root.into(), ..look(&[]) };
            f.seen(&l, Listing::default()).0["here"].show()
        };
        assert_eq!([here("Desktop"), here(r"D:\My Photos"), here(r"D:\")], ["Desktop", "My Photos", "D:"]);
        // Another start of Reshell gives other numbers.
        let other =
            Files::default().seen(&look(&["2026"]), Listing { items: all, more: 7, ..Default::default() }).2;
        assert!(other.iter().zip(&cards).all(|(a, b)| a.id != b.id));
    }

    #[test]
    fn a_skin_forgets_names_that_it_may_not_know_any_more() {
        for src in [
            "[permissions]\nfolders=['Desktop']\n[data.d]\nfrom='folder'\nfolder='Desktop'",
            "[permissions]\nnotifications=true\n[data.d]\nfrom='notifications'",
        ] {
            forgets(src);
        }
    }

    #[test]
    fn nobody_is_asked_about_a_source_that_is_not_filled_in() {
        let web = "from='web'\naddress='https://a.example/{ask.town}'\npick={x='x'}";
        let src = format!("[permissions]\nweb=['a.example']\n[ask.town]\n[data.d]\n{web}");
        let skin = reshell_skin::parse(&src).unwrap_or_else(|e| panic!("{e}"));
        let mut d = Desk::new(PathBuf::new(), skin.clone(), 1);
        d.filled = crate::web::filled(&skin, &|_| None);
        assert!(!d.asks_by_itself());
        d.filled = crate::web::filled(&skin, &|_| Some("Bath".into()));
        assert!(d.asks_by_itself());
        // What was copied has a question of its own, and is no reason to ask this one.
        let src = src.replace("[permissions]", "[data.c]\nfrom='clipboard'\n[permissions]\nclipboard=true");
        let skin = reshell_skin::parse(&src).unwrap_or_else(|e| panic!("{e}"));
        let mut d = Desk::new(PathBuf::new(), skin.clone(), 1);
        d.filled = crate::web::filled(&skin, &|_| None);
        assert!(!d.asks_by_itself() && d.asks_for_clips());
    }

    fn forgets(src: &str) {
        let mut d = Desk::new(PathBuf::new(), reshell_skin::parse(src).unwrap(), 1);
        assert!(d.asks_by_itself());
        // An answer that cannot be read is no reason to ask again and again.
        d.vain = true;
        assert!(!d.asks_by_itself());
        let told = Rc::new(Answer { known: true, ..Default::default() });
        for next in [Some(false), None] {
            d.answered(Some(true));
            assert!(d.session.hear("d", &told) && !d.vain && !d.asks_by_itself());
            d.answered(Some(true));
            assert!(d.session.fed.contains_key("d"));
            // Refused, or the skin asks for something else now.
            d.answered(next);
            assert!(d.session.fed.is_empty());
            assert_eq!(d.asks_by_itself(), next.is_none());
        }
    }

    #[test]
    fn files_of_a_kind_share_a_picture() {
        let f = Files::default();
        let of = |i: &Item| f.card(r"D:\My Photos", &[], i);
        let (a, b) = (of(&item("a.txt", Kind::File)), of(&item("b.txt", Kind::File)));
        assert!(a.picture == b.picture && a.id != b.id && is_file(a.picture));
        let exe = |name| item(name, Kind::File);
        assert_ne!(of(&exe("a.exe")).picture, of(&exe("b.exe")).picture);
        // One that is only online gets the icon of its kind, or it would be fetched.
        let away = |i: Item| of(&Item { online: true, ..i }).whose;
        assert_eq!(away(exe("a.exe")), Whose::Ending("exe".into()));
        assert_eq!(away(Item { dressed: true, ..item("in", Kind::Folder) }), Whose::Folder);
        assert!(matches!(of(&Item { dressed: true, ..item("in", Kind::Folder) }).whose, Whose::Own { .. }));
        // A changed program may have another icon.
        let newer = Item { changed: "2026-12-28T00:00:00".into(), ..exe("a.exe") };
        assert!(of(&newer).picture != of(&exe("a.exe")).picture && of(&newer).id == of(&exe("a.exe")).id);
        // A link to a folder has no size and looks like one.
        assert_eq!(of(&Item { size: None, ..item("way", Kind::Link) }).whose, Whose::Folder);
    }

    #[test]
    fn a_double_click_opens_once() {
        let (mut f, now) = (Files::default(), Instant::now());
        assert!(!f.again(1, now) && f.again(1, now));
        assert!(!f.again(2, now), "another file");
        assert!(!f.again(2, now + Duration::from_secs(6)), "later it is meant");
        let clicks = ["a", "a", "a", "b", "b"].map(|e| f.twice(e, now));
        assert_eq!(clicks, [false, true, false, false, true]);
    }
}
