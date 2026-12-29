//! The tasks and notes that Reshell keeps itself, in `items.toml` beside its settings. They belong to the person and not to
//! a skin, so all skins with the permission show the same ones, and they stay when a skin goes.
//!
//! Invariants:
//! - Before every change the file is read again, so what another program or the person has written there is not lost.
//! - What cannot be read is not written over. What makes no sense is kept in a file beside it: see `store.rs`.
//! - The one that was removed last can be put back, for as long as Reshell runs.
use crate::settings::quoted;
use crate::store;
use reshell_items::{Day, FIELDS, Given, Item, Kind, LONGEST_TITLE, cut, one_of};
use std::path::{Path, PathBuf};

const NAME: &str = "items.toml";
const TOP: &str =
    "# Your tasks and notes in Reshell. Reshell writes this file, and reads it again before each change.\n";
/// So many can be kept.
const MOST: usize = 2000;

#[derive(Default)]
pub struct Kept {
    folder: PathBuf,
    /// The text that `all` was read from.
    text: String,
    pub all: Vec<Item>,
    /// With its place among them.
    removed: Option<(usize, Item)>,
    /// The highest number that any of them had.
    last: u64,
}

impl Kept {
    pub fn new(folder: &Path) -> Kept {
        Kept { folder: folder.into(), ..Default::default() }
    }
    /// What kind the one is that can be put back.
    pub fn removed(&self) -> Option<Kind> {
        self.removed.as_ref().map(|r| r.1.kind)
    }

    /// See what is in the file now. True when that is something else than before.
    pub fn look(&mut self) -> Result<bool, String> {
        let file = self.folder.join(NAME);
        let text = match std::fs::read(&file) {
            Ok(t) => String::from_utf8_lossy(&t).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{} cannot be read: {e}", file.display())),
        };
        if text == self.text {
            return Ok(false);
        }
        let (all, whole) = parse(&text);
        if !whole {
            eprintln!("Not all of {} makes sense. What does not is left out", file.display());
        }
        let highest = all.iter().filter_map(|i| i.id.parse().ok()).max();
        (self.last, self.all, self.text) = (self.last.max(highest.unwrap_or(0)), all, text);
        Ok(true)
    }

    fn put(&mut self, all: Vec<Item>) -> Result<(), String> {
        let text = written(&all);
        store::write(&self.folder, NAME, &text, |old| parse(old).1)?;
        (self.all, self.text) = (all, text);
        Ok(())
    }

    pub fn add(&mut self, kind: Kind, title: &str, day: Option<Day>) -> Result<(), String> {
        self.look()?;
        if self.all.len() >= MOST {
            return Err(format!("Reshell keeps at most {MOST} tasks and notes. Remove some first."));
        }
        // On one line, as every list shows it.
        let line = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let title = cut(&line, LONGEST_TITLE);
        // The rest of a long one is not lost.
        let text = if line.chars().count() > LONGEST_TITLE { line } else { String::new() };
        let id = (self.last + 1).to_string();
        let (place, time, until) = (String::new(), None, None);
        let new = Item { id, kind, title, text, place, day, last: day, time, until, done: false };
        self.put(self.all.iter().cloned().chain([new]).collect())?;
        self.last += 1;
        Ok(())
    }

    /// Tick a task off, or on again. Only those of these kinds, which the skin may change.
    pub fn finish(&mut self, id: &str) -> Result<(), String> {
        self.look()?;
        let mut all = self.all.clone();
        match all.iter_mut().find(|i| i.id == id && i.kind == Kind::Task) {
            Some(i) => i.done = !i.done,
            None => return Ok(()),
        }
        self.put(all)
    }

    pub fn remove(&mut self, id: &str, kinds: &[Kind]) -> Result<(), String> {
        self.look()?;
        let mut all = self.all.clone();
        let Some(at) = all.iter().position(|i| i.id == id && kinds.contains(&i.kind)) else { return Ok(()) };
        let gone = all.remove(at);
        self.put(all)?;
        self.removed = Some((at, gone));
        Ok(())
    }

    /// Put the last one back where it was.
    pub fn undo(&mut self, kinds: &[Kind]) -> Result<(), String> {
        self.look()?;
        let Some((at, i)) = self.removed.clone().filter(|r| kinds.contains(&r.1.kind)) else { return Ok(()) };
        let mut all = self.all.clone();
        all.insert(at.min(all.len()), i);
        self.put(all)?;
        self.removed = None;
        Ok(())
    }
}

fn written(all: &[Item]) -> String {
    let mut out = String::from(TOP);
    let clock = |t: u16| format!("{:02}:{:02}", t / 60, t % 60);
    for i in all {
        out += &format!("\n[[item]]\nid = {}\nkind = {}\n", quoted(&i.id), quoted(i.kind.name()));
        let last = i.last.filter(|l| Some(*l) != i.day);
        let texts = [
            ("title", Some(i.title.clone())),
            ("text", Some(i.text.clone())),
            ("place", Some(i.place.clone())),
            ("day", i.day.map(|d| d.to_string())),
            ("last", last.map(|d| d.to_string())),
            ("time", i.time.map(clock)),
            ("until", i.until.map(clock)),
        ];
        for (name, t) in texts.into_iter().filter_map(|(n, t)| Some((n, t.filter(|t| !t.is_empty())?))) {
            out += &format!("{name} = {}\n", quoted(&t).replace('\n', "\\n"));
        }
        if i.done {
            out += "done = true\n";
        }
    }
    out
}

/// What is in it, and whether everything made sense.
fn parse(text: &str) -> (Vec<Item>, bool) {
    let Ok(all) = toml::de::DeTable::parse(text) else { return (vec![], false) };
    let Some(list) = all.get_ref().get("item") else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let given = |v: &toml::de::DeValue| match (v.as_str(), v.as_bool()) {
        (Some(t), _) => Given::Text(t.into()),
        (_, Some(f)) => Given::Flag(f),
        _ => Given::Other,
    };
    let one = |v: &toml::de::DeValue| {
        let t = v.as_table()?;
        let all: Vec<Given> =
            FIELDS.iter().map(|f| t.get(*f).map_or(Given::Nothing, |v| given(v.get_ref()))).collect();
        one_of(&all).ok()
    };
    let good: Vec<_> = list.iter().filter_map(|v| one(v.get_ref())).collect();
    let whole = good.len() == list.len();
    // One that somebody has written without a number gets the next one.
    let mut last = good.iter().filter_map(|(_, id)| id.as_ref()?.parse::<u64>().ok()).max().unwrap_or(0);
    let mut out: Vec<Item> = vec![];
    for (mut i, id) in good {
        i.id = match id.filter(|id| !out.iter().any(|o| o.id == *id)) {
            Some(id) => id,
            None => {
                last = last.saturating_add(1);
                last.to_string()
            }
        };
        out.push(i);
    }
    (out, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: [Kind; 2] = [Kind::Task, Kind::Note];

    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("reshell-items-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        f
    }
    fn titles(k: &Kept) -> Vec<&str> {
        k.all.iter().map(|i| &i.title[..]).collect()
    }

    #[test]
    fn what_is_kept_is_there_again() {
        let place = folder("again");
        let mut k = Kept::new(&place);
        let day = Day::parse("2027-01-03");
        k.add(Kind::Task, "Paint \"the\"\nboat \\ mast", day).unwrap();
        k.add(Kind::Note, &"a".repeat(900), None).unwrap();
        k.finish("1").unwrap();
        // That is no task.
        k.finish("2").unwrap();
        let mut again = Kept::new(&place);
        assert!(again.look().unwrap() && !again.look().unwrap());
        assert_eq!(again.all, k.all);
        assert_eq!((&again.all[0].title[..], again.all[0].day), ("Paint \"the\" boat \\ mast", day));
        assert!(again.all[0].done && !again.all[1].done);
        assert_eq!((again.all[1].title.len(), again.all[1].text.len()), (500, 900));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn the_last_one_that_was_removed_comes_back_to_its_place() {
        let place = folder("undo");
        let mut k = Kept::new(&place);
        ["a", "b", "c"].iter().for_each(|t| k.add(Kind::Note, t, None).unwrap());
        k.remove("2", &[Kind::Task]).unwrap();
        assert!(k.removed().is_none(), "a skin that may only change tasks removes no note");
        k.remove("2", &BOTH).unwrap();
        assert_eq!((titles(&k), k.removed()), (vec!["a", "c"], Some(Kind::Note)));
        k.undo(&[Kind::Task]).unwrap();
        assert_eq!(titles(&k), ["a", "c"]);
        k.undo(&BOTH).unwrap();
        k.undo(&BOTH).unwrap();
        assert_eq!((titles(&k), k.removed()), (vec!["a", "b", "c"], None));
        // A number is never used again: somebody may still show the old one.
        k.remove("3", &BOTH).unwrap();
        k.add(Kind::Note, "d", None).unwrap();
        assert_eq!(k.all[2].id, "4");
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn what_others_have_written_stays() {
        let place = folder("others");
        let mut k = Kept::new(&place);
        k.add(Kind::Note, "mine", None).unwrap();
        let file = place.join(NAME);
        let more =
            "\n[[item]]\nkind = \"task\"\ntitle = \"theirs\"\nday = \"2027-01-03\"\ntime = \"09:30\"\n";
        std::fs::write(&file, std::fs::read_to_string(&file).unwrap() + more).unwrap();
        k.finish("2").unwrap();
        assert_eq!((titles(&k), k.all[1].time, k.all[1].done), (vec!["mine", "theirs"], Some(570), true));
        // A mistake takes nothing else with it, and the file is kept as it was.
        let bad = std::fs::read_to_string(&file).unwrap() + "\n[[item]]\nkind = \"boat\"\ntitle = \"x\"\n";
        std::fs::write(&file, &bad).unwrap();
        k.add(Kind::Note, "new", None).unwrap();
        assert_eq!(titles(&k), ["mine", "theirs", "new"]);
        assert_eq!(std::fs::read_to_string(place.join(store::broken_name(NAME))).unwrap(), bad);
        // A folder stands where the file should be: it cannot be read, so nothing is changed.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(k.add(Kind::Note, "lost", None).is_err());
        assert_eq!(k.all.len(), 3);
        std::fs::remove_dir_all(place).unwrap();
    }
}
