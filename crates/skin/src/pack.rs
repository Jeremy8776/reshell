//! A pack: a folder with several skins, and beside them a small file that says what it is. The file may be missing. It
//! is data only: a skin in a pack asks for what it may do like any other.
use crate::live::text;
use crate::read::table;
use crate::reader::{Problems, Reader, Section};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    /// Empty when it does not say.
    pub name: String,
    pub author: String,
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
        let one = |key| top.text(key).map_or("", |t| t.0).trim().to_string();
        let pack = Pack { name: one("name"), author: one("author") };
        top.finish();
        match rd.problems() {
            Some(p) => Err(p),
            None => Ok(pack),
        }
    }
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
}
