//! The texts and pictures in Windows' own clipboard history, putting one of them back on the clipboard, and taking them out.
//!
//! Windows keeps the history, encrypts what it keeps and leaves out what a program marks. So nothing is kept here.
//!
//! Invariants:
//! - A copy with the mark [`NEVER`], or one that says no in [`MAY`], is never told, also if Windows should have it.
//! - What was copied is told to whoever asked and to nobody else. It is in no message about an error, and not in what
//!   `{:?}` makes of a [`Clip`]. It is forgotten here as soon as nobody shows it.
//! - The history is never switched on or off, because that is a setting of the person.
//! - Nothing is taken out but what is named in [`Clips::remove`], or all of it by [`Clips::clear`].
mod history;

use crate::Answer;
use crate::listing::local;
use history::Line;
use std::fmt;
use std::sync::Arc;

/// Windows keeps 25, and those that are pinned.
pub const MOST_CLIPS: usize = 100;
/// So much of a text is told. Putting it back brings all of it.
pub const LONGEST_CLIP: usize = 1000;
/// A picture with more bytes than this is left out. A screenshot of two large screens has less.
const LARGEST: u64 = 160 << 20;

/// The mark that keeps a copy out, whatever it holds. Windows leaves such a copy out itself, so this is to be sure.
///
/// There is an older one, "Clipboard Viewer Ignore", that Windows does not know: it keeps the copy and forgets the mark (tried
/// on 28/12/2026). So a copy with only that one is in Windows' own list, and in this one.
const NEVER: &str = "ExcludeClipboardContentFromMonitorProcessing";
/// This one holds a number, and 0 keeps the copy out.
const MAY: &str = "CanIncludeInClipboardHistory";

/// A copied picture, made small enough for a list.
#[derive(Default, PartialEq, Eq)]
pub struct Shrunk {
    /// Its real size.
    pub wide: u32,
    pub high: u32,
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// Makes it of the bytes of a picture file.
pub type Shrink = fn(&[u8]) -> Option<Shrunk>;

/// One text or picture that was copied.
#[derive(Clone, Default, PartialEq)]
pub struct Clip {
    /// What Windows calls it.
    pub id: String,
    /// Its beginning, when it is long. Empty for a picture.
    pub text: String,
    pub picture: Option<Arc<Shrunk>>,
    /// When, by the clock on the wall: `2026-12-28T12:30:05`.
    pub time: String,
}

impl fmt::Debug for Clip {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let what = if self.picture.is_some() { "a picture" } else { "a text" };
        write!(f, "Clip({what}, {} letters, {})", self.text.chars().count(), self.time)
    }
}

#[derive(Debug)]
pub enum ClipNews {
    /// All of them, the newest first. It is different each time.
    All(Answer<Vec<Clip>>),
    /// The whole of one text, because [`Clips::whole`] asked for it.
    Whole(Clip),
}

pub struct Clips(Line);

#[derive(PartialEq)]
enum Todo {
    /// With the pictures, or only the texts.
    Watch(bool),
    Rest,
    Use(String),
    Whole(String),
    Remove(Vec<String>),
    Clear,
}

impl Clips {
    pub fn new(shrink: Shrink, tell: impl Fn(ClipNews) + Send + 'static) -> Clips {
        Clips(Line::new(shrink, Box::new(tell)))
    }
    /// `None`: nobody shows them any more. Otherwise whether somebody shows the pictures too.
    pub fn watch(&mut self, on: Option<bool>) {
        if on.is_some() || self.0.started() {
            self.0.send(on.map_or(Todo::Rest, Todo::Watch));
        }
    }
    /// Tell the whole text of this one.
    pub fn whole(&mut self, id: String) {
        self.0.send(Todo::Whole(id));
    }
    /// Put this one on the clipboard again, with all its forms.
    pub fn put_back(&mut self, id: String) {
        self.0.send(Todo::Use(id));
    }
    /// Take these out of the history, also when they are pinned.
    pub fn remove(&mut self, ids: Vec<String>) {
        self.0.send(Todo::Remove(ids));
    }
    /// Empty the history, as "Clear all" of Windows does: pictures too, but nothing that is pinned.
    pub fn clear(&mut self) {
        self.0.send(Todo::Clear);
    }
}

/// One in the history: what Windows calls it, when it was copied, and how to get at it.
struct Found<T>(String, i64, T);

/// Where the history is. A trait, so that the tests need not touch the one of the person.
trait Board {
    type Item: Clone;
    fn all(&self) -> Answer<Vec<Found<Self::Item>>>;
    /// The names of its forms.
    fn forms(&self, i: &Self::Item) -> Vec<String>;
    /// The number in [`MAY`].
    fn may(&self, i: &Self::Item) -> Option<u32>;
    fn text(&self, i: &Self::Item) -> Option<String>;
    /// The bytes of a picture file, when it has a picture.
    fn picture(&self, i: &Self::Item) -> Option<Vec<u8>>;
    fn put_back(&self, i: &Self::Item);
    fn remove(&self, i: &Self::Item);
    fn clear(&self);
}

/// Whether the program that copied it wants it in no history. When it cannot be told, it does.
fn kept_out(forms: &[String], may: impl Fn() -> Option<u32>) -> bool {
    let has = |mark: &str| forms.iter().any(|f| f.eq_ignore_ascii_case(mark));
    has(NEVER) || has(MAY) && may().is_none_or(|n| n == 0)
}

/// How a copied text is shown. Lines stay, and nothing else that cannot be seen. `None`: there is nothing to see.
pub fn plain(t: &str) -> Option<String> {
    let t = t.trim().replace("\r\n", "\n");
    let shown = t.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c });
    let shown: String = shown.take(LONGEST_CLIP).collect();
    (!shown.is_empty()).then_some(shown)
}

/// Those that were read, because each is read once. Without a clip: one that nobody may see, or that is neither a text nor a
/// picture that was asked for.
struct Memory {
    all: Vec<(String, Option<Clip>)>,
    /// `None`: only the texts.
    shrink: Option<Shrink>,
}

impl Memory {
    fn look<B: Board>(&mut self, board: &B) -> Answer<Vec<Clip>> {
        let mut found = board.all()?;
        found.sort_by_key(|f| std::cmp::Reverse(f.1));
        let read = |Found(id, at, item): Found<B::Item>| {
            if let Some(k) = self.all.iter().find(|k| k.0 == id) {
                return k.clone();
            }
            let open = !kept_out(&board.forms(&item), || board.may(&item));
            let text = open.then(|| board.text(&item)).flatten().and_then(|t| plain(&t));
            // What has both is a text with its picture, such as cells of a table.
            let shrink = self.shrink.filter(|_| open && text.is_none());
            let picture = shrink.and_then(|s| s(&board.picture(&item)?)).map(Arc::new);
            let time = || local(at).unwrap_or_default();
            let clip = (text.is_some() || picture.is_some()).then(|| Clip {
                id: id.clone(),
                text: text.unwrap_or_default(),
                picture,
                time: time(),
            });
            (id, clip)
        };
        self.all = found.into_iter().map(read).collect();
        Ok(self.all.iter().filter_map(|k| k.1.clone()).take(MOST_CLIPS).collect())
    }

    /// Do what the person has clicked. What is not known here was never shown to them.
    fn obey<B: Board>(&self, board: &B, what: Todo) -> Option<Clip> {
        let clip = |id: &String| self.all.iter().find(|k| k.0 == *id).and_then(|k| k.1.as_ref());
        let shown = |id: &String| clip(id).is_some();
        let of = |ids: Vec<String>| {
            let all = board.all().unwrap_or_default().into_iter();
            all.filter(move |f| ids.contains(&f.0)).map(|f| f.2)
        };
        match what {
            Todo::Whole(id) => {
                let its = clip(&id).filter(|c| c.picture.is_none())?.clone();
                let text = of(vec![id]).next().and_then(|i| board.text(&i))?;
                return Some(Clip { text, ..its });
            }
            Todo::Use(id) if shown(&id) => of(vec![id]).for_each(|i| board.put_back(&i)),
            Todo::Remove(mut ids) => {
                ids.retain(shown);
                of(ids).for_each(|i| board.remove(&i));
            }
            Todo::Clear => board.clear(),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const DAY: i64 = 134_117_856_000_000_000;

    #[derive(Clone)]
    struct Item {
        id: String,
        forms: Vec<String>,
        may: Option<u32>,
        text: Option<String>,
    }
    /// A history of our own.
    #[derive(Default)]
    struct Made {
        all: RefCell<Vec<(i64, Item)>>,
        /// What Windows leaves alone when it clears.
        pinned: Vec<String>,
        off: bool,
        reads: Cell<usize>,
        back: RefCell<Vec<String>>,
    }
    impl Made {
        fn add(&self, id: &str, text: &str, forms: &[&str], may: Option<u32>) {
            let forms = forms.iter().map(|f| f.to_string()).collect();
            let at = self.all.borrow().len() as i64;
            let i = Item { id: id.into(), forms, may, text: Some(text.into()) };
            self.all.borrow_mut().push((DAY + at, i));
        }
    }
    impl Board for Made {
        type Item = Item;
        fn all(&self) -> Answer<Vec<Found<Item>>> {
            if self.off {
                return Err("off".into());
            }
            Ok(self.all.borrow().iter().map(|(t, i)| Found(i.id.clone(), *t, i.clone())).collect())
        }
        fn forms(&self, i: &Item) -> Vec<String> {
            i.forms.clone()
        }
        fn may(&self, i: &Item) -> Option<u32> {
            i.may
        }
        fn text(&self, i: &Item) -> Option<String> {
            self.reads.set(self.reads.get() + 1);
            i.text.clone()
        }
        fn picture(&self, i: &Item) -> Option<Vec<u8>> {
            i.forms.contains(&"Bitmap".to_string()).then(|| i.id.clone().into_bytes())
        }
        fn put_back(&self, i: &Item) {
            self.back.borrow_mut().push(i.id.clone());
        }
        fn remove(&self, i: &Item) {
            self.all.borrow_mut().retain(|a| a.1.id != i.id);
        }
        fn clear(&self) {
            self.all.borrow_mut().retain(|a| self.pinned.contains(&a.1.id));
        }
    }
    fn texts() -> Memory {
        Memory { all: vec![], shrink: None }
    }
    fn ids(m: &mut Memory, b: &Made) -> Vec<String> {
        m.look(b).unwrap().into_iter().map(|c| c.id).collect()
    }

    #[test]
    fn what_a_program_marks_is_never_told_and_never_read() {
        let (b, mut m) = (Made::default(), texts());
        b.add("excluded", "secret", &["Text", "ExcludeClipboardContentFromMonitorProcessing"], None);
        b.add("other letters", "secret", &["excludeclipboardcontentfrommonitorprocessing"], None);
        b.add("may not", "secret", &["Text", MAY], Some(0));
        b.add("cannot tell", "secret", &["Text", MAY], None);
        assert_eq!(m.look(&b), Ok(vec![]));
        assert_eq!(b.reads.get(), 0, "not even looked at");
        // One that asks for it, and one that only does not want to leave the computer, are fine.
        b.add("may", "a", &["Text", MAY], Some(1));
        b.add("stays here", "b", &["Text", "CanUploadToCloudClipboard"], Some(0));
        assert_eq!(ids(&mut m, &b), ["stays here", "may"]);
        // What is not shown can be neither put back nor taken out.
        m.obey(&b, Todo::Use("excluded".into()));
        m.obey(&b, Todo::Remove(vec!["excluded".into(), "nobody".into()]));
        assert_eq!((b.back.borrow().len(), b.all.borrow().len()), (0, 6));
    }

    #[test]
    fn there_is_a_limit_to_how_many_and_how_long() {
        let (b, mut m) = (Made::default(), texts());
        (0..MOST_CLIPS + 5).for_each(|i| b.add(&i.to_string(), "x", &["Text"], None));
        let got = ids(&mut m, &b);
        assert_eq!((got.len(), &got[0][..], &got[MOST_CLIPS - 1][..]), (MOST_CLIPS, "104", "5"));
        assert_eq!(plain(&"é".repeat(5000)).unwrap().chars().count(), LONGEST_CLIP);
        assert_eq!(plain(" a\tb\r\nc\u{7}d ").as_deref(), Some("a b\nc d"));
        assert_eq!(plain(" \r\n\t"), None);
    }

    #[test]
    fn each_is_read_once_and_only_texts_are_told() {
        let (b, mut m) = (Made::default(), texts());
        b.add("a", "one", &["Text"], None);
        b.add("picture", "", &["Bitmap"], None);
        assert_eq!([ids(&mut m, &b), ids(&mut m, &b)], [["a"], ["a"]]);
        b.add("b", "two", &["Text"], None);
        let all = m.look(&b).unwrap();
        assert_eq!((all[0].text.as_str(), all[0].time.len(), b.reads.get()), ("two", 19, 3));
    }

    #[test]
    fn pictures_come_only_when_they_are_asked_for() {
        let b = Made::default();
        b.add("picture", "", &["Bitmap"], None);
        b.add("cells", "1 2", &["Text", "Bitmap"], None);
        b.add("secret", "", &["Bitmap", NEVER], None);
        b.add("broken", "", &["Bitmap"], None);
        let shrink: Shrink = |bytes| (bytes != b"broken").then(|| Shrunk { wide: 7, ..Default::default() });
        let mut m = Memory { all: vec![], shrink: Some(shrink) };
        let all = m.look(&b).unwrap();
        assert_eq!(all.iter().map(|c| &c.id[..]).collect::<Vec<_>>(), ["cells", "picture"]);
        assert!(all[0].picture.is_none() && all[1].picture.as_ref().is_some_and(|p| p.wide == 7));
        assert_eq!(ids(&mut texts(), &b), ["cells"]);
        // Only a text can be had as a whole.
        assert!(m.obey(&b, Todo::Whole("picture".into())).is_none());
        assert!(m.obey(&b, Todo::Whole("secret".into())).is_none());
    }

    #[test]
    fn the_whole_of_a_long_text_comes_when_it_is_asked_for() {
        let (b, mut m) = (Made::default(), texts());
        let long = format!("  {}\r\n", "é".repeat(5000));
        b.add("a", &long, &["Text"], None);
        assert_eq!(m.look(&b).unwrap()[0].text.chars().count(), LONGEST_CLIP);
        assert_eq!(m.obey(&b, Todo::Whole("a".into())).unwrap().text, long);
    }

    #[test]
    fn a_click_puts_back_takes_out_and_clears() {
        let (b, mut m) = (Made { pinned: vec!["b".into()], ..Default::default() }, texts());
        ["a", "b", "c", "d"].iter().for_each(|i| b.add(i, i, &["Text"], None));
        assert_eq!(ids(&mut m, &b), ["d", "c", "b", "a"]);
        m.obey(&b, Todo::Use("b".into()));
        assert_eq!(*b.back.borrow(), ["b"]);
        m.obey(&b, Todo::Remove(vec!["a".into()]));
        assert_eq!(ids(&mut m, &b), ["d", "c", "b"]);
        m.obey(&b, Todo::Clear);
        assert_eq!(ids(&mut m, &b), ["b"], "what is pinned stays, as Windows has it");
        assert_eq!(m.all.len(), 1, "and the others are forgotten here as well");
    }

    #[test]
    fn a_history_that_is_off_is_a_message_and_no_text_is_in_any() {
        let (mut b, mut m) = (Made::default(), texts());
        b.add("a", "very secret", &["Text"], None);
        let said = format!("{:?}", m.look(&b));
        assert!(said.contains("11 letters") && !said.contains("secret"), "{said}");
        b.off = true;
        assert_eq!(m.look(&b), Err("off".into()));
    }
}
