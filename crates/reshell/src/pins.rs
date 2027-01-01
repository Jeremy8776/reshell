//! The texts that the person has pinned in a skin that shows what they have copied. Windows lets no program pin something in its own
//! history, so these are kept here, beside the settings.
//!
//! Invariants:
//! - Only what the person has pinned by a click is ever in the file, and only until they let it go.
//! - In the file each is encrypted by Windows for this account, see `sealed.rs`. Nothing here is printed, and no message has any of it.
//! - One that cannot be opened makes the file count as broken, so the next change keeps the old file beside the new one.
use crate::sealed;
use crate::settings::quoted;
use crate::store;
use reshell_sources::{Answer, Clip, plain_clip};
use std::path::{Path, PathBuf};
use toml::de::DeTable;

const NAME: &str = "pins.toml";
const TIE: &[u8] = b"a copied text that is pinned";
pub const MOST: usize = 50;
/// Letters. A longer text is a document, and not something to have at hand.
const LONGEST: usize = 100_000;

/// A text that is pinned, the whole of it.
#[derive(Clone, PartialEq)]
pub struct Pin {
    pub text: String,
    /// When it was copied.
    pub time: String,
}

impl Pin {
    /// As a list shows it, and as the history has the same text.
    pub fn shown(&self) -> String {
        plain_clip(&self.text).unwrap_or_default()
    }
}

#[derive(Default)]
pub struct Pins {
    place: PathBuf,
    /// The one that was pinned last comes first. `None`: nobody has looked yet.
    all: Option<Vec<Pin>>,
    /// What the history had in it last, for as long as a panel shows it.
    pub seen: Option<Answer<Vec<Clip>>>,
    /// The version of the pictures. Another one each time somebody begins or stops to show them: a panel that opens again is painted
    /// before they are back, and only a new version has it painted once more.
    pub round: u32,
}

fn parse(text: &str) -> (Vec<Pin>, bool) {
    let Ok(file) = DeTable::parse(text) else { return (vec![], false) };
    let Some(list) = file.get_ref().get("pin") else { return (vec![], true) };
    let Some(list) = list.get_ref().as_array() else { return (vec![], false) };
    let one = |v: &toml::Spanned<toml::de::DeValue>| {
        let t = v.get_ref().as_table()?;
        let text = |n: &str| t.get(n)?.get_ref().as_str().map(String::from);
        let open = sealed::open(&sealed::bytes(&text("sealed")?)?, TIE)?;
        Some(Pin { text: open, time: text("time")? })
    };
    let out: Vec<Pin> = list.iter().filter_map(one).take(MOST).collect();
    let whole = out.len() == list.len();
    (out, whole)
}

fn write(place: &Path, all: &[Pin]) -> Result<(), String> {
    let mut text = String::from("# Texts that you have pinned. Windows encrypts them for your account.\n");
    for p in all {
        let sealed =
            sealed::seal(&p.text, TIE).ok_or("Windows did not encrypt the text, so it is not pinned")?;
        text += &format!("\n[[pin]]\ntime = {}\nsealed = \"{}\"\n", quoted(&p.time), sealed::hex(&sealed));
    }
    store::write(place, NAME, &text, |old| parse(old).1)
}

impl Pins {
    pub fn new(place: PathBuf) -> Pins {
        Pins { place, ..Pins::default() }
    }

    pub fn all(&mut self) -> &[Pin] {
        let place = &self.place;
        self.all.get_or_insert_with(|| {
            let (all, whole) = parse(&store::read(place, NAME));
            if !whole {
                eprintln!(
                    "Not all of {} makes sense, so some pinned texts are missing",
                    place.join(NAME).display()
                );
            }
            all
        })
    }

    fn change(&mut self, all: Vec<Pin>) -> Result<(), String> {
        write(&self.place, &all)?;
        self.all = Some(all);
        Ok(())
    }

    pub fn add(&mut self, p: Pin) -> Result<(), String> {
        let mut all = self.all().to_vec();
        all.retain(|a| a.text != p.text);
        if all.len() >= MOST {
            return Err(format!("{MOST} texts are pinned, and that is the most. Let one go first"));
        }
        if p.text.chars().count() > LONGEST {
            return Err("This text is too long to be pinned".into());
        }
        all.insert(0, p);
        self.change(all)
    }

    /// Let go of those for which this holds.
    pub fn drop_if(&mut self, which: impl Fn(&Pin) -> bool) -> Result<(), String> {
        let mut all = self.all().to_vec();
        let before = all.len();
        all.retain(|p| !which(p));
        if all.len() == before { Ok(()) } else { self.change(all) }
    }

    /// Nobody shows them any more.
    pub fn forget(&mut self) {
        (self.all, self.seen) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str) -> Pin {
        Pin { text: text.into(), time: "2027-01-01T12:00:00".into() }
    }

    #[test]
    fn a_pinned_text_stays_and_nobody_can_read_it_in_the_file() {
        let place = std::env::temp_dir().join(format!("reshell-pins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        let mut a = Pins::new(place.clone());
        assert!(a.all().is_empty());
        a.add(p("Harbour Lane\r\n  \"12\"")).unwrap();
        a.add(p("Bread")).unwrap();
        a.add(p("Bread")).unwrap();
        let file = std::fs::read_to_string(place.join(NAME)).unwrap();
        assert!(!file.contains("Bread") && !file.contains("Harbour"));
        let mut b = Pins::new(place.clone());
        assert!(b.all() == [p("Bread"), p("Harbour Lane\r\n  \"12\"")]);
        assert_eq!(b.all()[1].shown(), "Harbour Lane\n  \"12\"");
        b.drop_if(|p| p.text == "Bread").unwrap();
        a.forget();
        assert!(a.all().len() == 1);
        // One that was sealed for somebody else is no text, and the old file is kept.
        std::fs::write(place.join(NAME), format!("{file}\n[[pin]]\ntime='x'\nsealed='00ff'\n")).unwrap();
        a.forget();
        assert!(a.all().len() == 2);
        a.drop_if(|_| true).unwrap();
        assert!(place.join(store::broken_name(NAME)).exists());
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn there_is_a_limit_to_how_many_and_how_long() {
        let all: Vec<Pin> = (0..MOST).map(|i| p(&i.to_string())).collect();
        let mut a = Pins { all: Some(all), ..Pins::default() };
        assert!(a.add(p("one more")).unwrap_err().contains("the most"));
        let mut a = Pins { all: Some(vec![]), ..Pins::default() };
        assert!(a.add(p(&"x".repeat(LONGEST + 1))).unwrap_err().contains("too long"));
    }
}
