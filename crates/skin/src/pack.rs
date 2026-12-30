//! A pack: a folder with several skins, and beside them a small file, `pack.toml`, that says what it is. The file may be missing.
//! It is data only: a skin in a pack asks for what it may do like any other.
//!
//! The same file is in every package, the one file in which a skin or a pack is passed on. There it has to say more, see
//! [`Pack::lacks`], and there it also stands beside a skin that comes alone.
use crate::live::text;
use crate::read::table;
use crate::reader::{Problems, Reader, Section};

/// What this Reshell writes and reads. A later one may add to it, and then counts on.
pub const PACK_FORMAT: u8 = 1;
/// Letters of each thing that it says.
const LONGEST: usize = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    /// Empty when it does not say, like all of these.
    pub name: String,
    pub author: String,
    /// As its maker counts, such as `1.2`. Nothing is worked out from it.
    pub version: String,
    /// What others may do with it, such as `MIT`, in the words of its maker.
    pub licence: String,
    /// The oldest Reshell in which it works, such as `0.1.0`.
    pub reshell: String,
}

impl Pack {
    /// From the bytes of its file, or the reason why there are none.
    pub fn read(file: &crate::Read) -> Result<Pack, Problems> {
        Pack::parse(&text(file)?)
    }

    pub fn parse(src: &str) -> Result<Pack, Problems> {
        let mut rd = Reader::new(src);
        rd.what = "a pack";
        let doc = table(&rd, src)?;
        let top = Section::new(&rd, "", 0, Some(doc.get_ref()));
        if top.number("format", 1.0..=f32::MAX).is_some_and(|n| n > PACK_FORMAT.into()) {
            // What else is in it nobody here can know.
            return Err(Problems::general("It was made for a newer Reshell"));
        }
        let one = |key| top.text(key).map_or(String::new(), |t| plain(t.0));
        let pack = Pack {
            name: one("name"),
            author: one("author"),
            version: one("version"),
            licence: one("licence"),
            reshell: one("reshell"),
        };
        top.finish();
        match rd.problems() {
            Some(p) => Err(p),
            None => Ok(pack),
        }
    }

    /// The file that says this.
    pub fn write(&self) -> String {
        let all = [
            ("name", &self.name),
            ("author", &self.author),
            ("version", &self.version),
            ("licence", &self.licence),
            ("reshell", &self.reshell),
        ];
        let line = |(key, says): (&str, &String)| {
            let says = plain(says).replace('\\', "\\\\").replace('"', "\\\"");
            if says.is_empty() { String::new() } else { format!("{key} = \"{says}\"\n") }
        };
        format!("format = {PACK_FORMAT}\n{}", all.map(line).concat())
    }

    /// Why this cannot be passed on yet, as a sentence: whoever gets it has to know what it is, whose, and what they may do with it.
    pub fn lacks(&self) -> Option<String> {
        let all = [
            ("a name", &self.name),
            ("the name of its author", &self.author),
            ("a version, such as 1.0", &self.version),
            ("a licence, such as MIT or CC BY 4.0", &self.licence),
        ];
        let empty = |t: &str| !t.chars().any(char::is_alphanumeric);
        if let Some((what, _)) = all.iter().find(|a| empty(a.1)) {
            return Some(format!("It needs {what}."));
        }
        let long = all.iter().find(|a| a.1.chars().count() > LONGEST);
        long.map(|(what, _)| format!("It needs {what}, with not more than {LONGEST} letters."))
    }
}

/// On one line, and without letters that nobody sees.
fn plain(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_says_what_it_is() {
        let p = Pack::parse("name = ' Neon '\nauthor = 'Ann'").unwrap();
        assert_eq!((&p.name[..], &p.author[..]), ("Neon", "Ann"));
        assert_eq!(Pack::parse("").unwrap(), Pack::default());
        assert!(Pack::parse("nam = 'x'").unwrap_err().to_string().contains("Did you mean \"name\""));
    }

    #[test]
    fn what_is_written_reads_the_same() {
        let p = Pack {
            name: r#"It's "Neon" \ blue"#.into(),
            author: "Ann".into(),
            version: "1.0".into(),
            licence: "MIT".into(),
            reshell: "0.1.0".into(),
        };
        assert_eq!(Pack::parse(&p.write()).unwrap(), p);
        assert_eq!(p.lacks(), None);
        // Nobody gets another line into it.
        let odd = Pack { name: "a\"\nauthor = \"Bob".into(), ..Pack::default() };
        let read = Pack::parse(&odd.write()).unwrap();
        assert_eq!((&read.name[..], &read.author[..]), ("a\" author = \"Bob", ""));
        let newer = Pack::parse("format = 2\nname = 'x'\nmood = 'blue'").unwrap_err();
        assert!(newer.to_string().contains("newer Reshell"), "{newer}");
    }

    #[test]
    fn to_be_passed_on_it_has_to_say_all() {
        let whole = Pack::parse("name='a'\nauthor='b'\nversion='1'\nlicence='MIT'").unwrap();
        assert_eq!(whole.lacks(), None);
        for (pack, what) in [
            (Pack { name: String::new(), ..whole.clone() }, "a name"),
            (Pack { author: "...".into(), ..whole.clone() }, "author"),
            (Pack { version: String::new(), ..whole.clone() }, "version"),
            (Pack { licence: String::new(), ..whole.clone() }, "licence"),
            (Pack { name: "x".repeat(61), ..whole.clone() }, "60 letters"),
        ] {
            assert!(pack.lacks().unwrap().contains(what), "{what}");
        }
    }
}
