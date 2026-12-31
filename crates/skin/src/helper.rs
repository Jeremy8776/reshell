//! `from = "helper"`: what a program says that the person has put on their computer. Here is what a skin says about it,
//! and what stands in the `helper.toml` of that program. The crate `sources` runs it.
//!
//! Invariants:
//! - A skin only names a helper. It cannot say what is run, bring it along or tell it anything.
//! - A `helper.toml` says all that is run, in letters that can be seen, and no more than a question has room for. So the
//!   person reads the whole of it before they say yes.
use crate::feed::MOST_FEEDS;
use crate::live::{Read, text};
use crate::read::table;
use crate::read_web::{Taken, taken};
use crate::reader::{Problems, Reader, Section};
use crate::skin::Skin;

/// Letters of the name of a folder, by which a skin names a helper.
const LONGEST: usize = 40;
/// Letters of what the person reads.
const LONGEST_NAME: usize = 40;
const MOST_ARGS: usize = 30;
/// Letters of `run` and all arguments together.
const LONGEST_COMMAND: usize = 1000;
/// Bytes of the file.
pub const MAX_HELPER_BYTES: usize = 16 * 1024;

/// What a skin wants from one.
#[derive(Clone, Debug, PartialEq)]
pub struct Helping {
    /// The name of its folder.
    pub helper: String,
    pub taken: Taken,
}

/// Whether a folder of a helper can have this name. So it is never a way to somewhere else.
pub fn is_helper_name(n: &str) -> bool {
    let good = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
    !n.is_empty() && n.len() <= LONGEST && n.chars().all(good) && !reserved(n)
}

/// Names that Windows keeps for devices.
fn reserved(n: &str) -> bool {
    let n = n.to_ascii_lowercase();
    let port = |p| n.strip_prefix(p).is_some_and(|d: &str| d.len() == 1 && d.as_bytes()[0].is_ascii_digit());
    ["con", "prn", "aux", "nul"].contains(&&n[..]) || port("com") || port("lpt")
}

fn wrong_name(n: &str) -> String {
    format!(
        "\"{n}\" cannot be the name of a helper. Use the name of its folder, with letters from a to z, digits, _ and -"
    )
}

/// What the skin wants to be allowed. Windows takes large and small letters for the same.
pub(crate) fn allowed(s: &Section) -> Vec<String> {
    let all = s.texts("helpers").unwrap_or_default();
    if let Some(h) = all.get(MOST_FEEDS) {
        s.rd.report(h.1, format!("a skin can ask for at most {MOST_FEEDS} helpers"));
    }
    let mut out: Vec<String> = vec![];
    for (n, at) in all {
        if !is_helper_name(n) {
            s.rd.report(at, wrong_name(n));
        } else if !out.contains(&n.to_ascii_lowercase()) {
            out.push(n.to_ascii_lowercase());
        }
    }
    out
}

pub(crate) fn read(s: &Section) -> Option<Helping> {
    let taken = taken(s);
    if !s.has("helper") {
        s.rd.report(s.at, "this needs helper = and the name of its folder, such as \"gpu\"");
    }
    let (helper, at) = s.text("helper")?;
    if !is_helper_name(helper) {
        s.rd.report(at, wrong_name(helper));
        return None;
    }
    Some(Helping { helper: helper.to_ascii_lowercase(), taken })
}

/// What only shows when the whole file has been read.
pub(crate) fn check(rd: &Reader, at: usize, skin: &Skin, h: &Helping) {
    let n = &h.helper;
    if !skin.asks.helpers.contains(n) {
        rd.report(at, format!("this needs permission: add helpers = [\"{n}\"] under [permissions]"));
    }
}

/// A `helper.toml`.
#[derive(Clone, Debug, PartialEq)]
pub struct HelperFile {
    /// What the person calls it.
    pub name: String,
    /// The program, as it is written there.
    pub run: String,
    pub args: Vec<String>,
    /// Seconds. It says one thing and ends, and is started again this often. `None`: it runs on.
    pub every: Option<f32>,
}

/// A letter that a question cannot show, or that changes how the ones beside it look.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{61c}'
                | '\u{115f}'
                | '\u{1160}'
                | '\u{180e}'
                | '\u{3164}'
                | '\u{feff}'
                | '\u{ffa0}'
        )
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202f}' | '\u{2060}'..='\u{206f}' | '\u{e0000}'..='\u{e0fff}')
        || c.is_whitespace() && c != ' '
}

impl HelperFile {
    /// From the bytes of its file, or the reason why it cannot be used.
    pub fn read(file: &Read) -> Result<HelperFile, Problems> {
        if file.as_ref().is_ok_and(|b| b.len() > MAX_HELPER_BYTES) {
            return Err(Problems::general(format!(
                "The file is larger than {} KiB",
                MAX_HELPER_BYTES / 1024
            )));
        }
        HelperFile::parse(&text(file)?)
    }

    pub fn parse(src: &str) -> Result<HelperFile, Problems> {
        let mut rd = Reader::new(src);
        rd.what = "a helper";
        let doc = table(&rd, src)?;
        let top = Section::new(&rd, "", 0, Some(doc.get_ref()));
        if !top.has("format") {
            rd.report(0, "a helper.toml begins with format = 1");
        }
        top.number("format", 1.0..=1.0);
        let seen = |key: &str, t: &str, at: usize| {
            if t.contains(unseen) {
                rd.report(at, format!("{key} has a letter in it that nobody can see"));
            }
        };
        let need = |key: &'static str, why: &str| {
            if !top.has(key) {
                rd.report(0, format!("a helper needs {key} = and {why}"));
            }
            let (t, at) = top.text(key)?;
            if t.trim().is_empty() {
                rd.report(at, format!("{key} cannot be empty"));
            }
            seen(key, t, at);
            Some((t.to_string(), at))
        };
        let name = need("name", "what it is called, such as \"Graphics card\"");
        if let Some((_, at)) = name.as_ref().filter(|n| n.0.chars().count() > LONGEST_NAME) {
            rd.report(*at, format!("name can have at most {LONGEST_NAME} letters"));
        }
        let run = need("run", "the program, such as \"python\"");
        let args = top.texts("args").unwrap_or_default();
        args.iter().for_each(|(a, at)| seen("args", a, *at));
        if let Some(a) = args.get(MOST_ARGS) {
            rd.report(a.1, format!("args can have at most {MOST_ARGS} of them"));
        }
        let letters = |t: &str| t.chars().count();
        let long: usize = args.iter().map(|a| letters(a.0)).sum();
        if long + run.as_ref().map_or(0, |r| letters(&r.0)) > LONGEST_COMMAND {
            let at = args.first().map_or(0, |a| a.1);
            rd.report(
                at,
                format!("run and args have more than {LONGEST_COMMAND} letters, which is more than a question can show"),
            );
        }
        let every = top.number("every", 5.0..=86400.0);
        let args = args.into_iter().map(|a| a.0.to_string()).collect();
        top.finish();
        match (rd.problems(), name, run) {
            (None, Some((name, _)), Some((run, _))) => Ok(HelperFile { name, run, args, every }),
            (Some(p), ..) => Err(p),
            _ => Err(Problems::general("The file has no helper in it")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str =
        "format = 1\nname = \"Graphics card\"\nrun = \"python\"\nargs = [\"gpu.py\", \"a b\"]\n";

    fn wrong(src: &str) -> String {
        HelperFile::parse(src).expect_err(src).to_string()
    }

    #[test]
    fn the_file_of_a_helper_says_what_is_run() {
        let h = HelperFile::parse(GOOD).unwrap();
        assert_eq!((&h.name[..], &h.run[..], h.every), ("Graphics card", "python", None));
        assert_eq!(h.args, ["gpu.py", "a b"]);
        assert_eq!(HelperFile::parse(&format!("{GOOD}every = 60")).unwrap().every, Some(60.0));
        assert!(HelperFile::read(&Ok(GOOD.into())).is_ok());
    }

    #[test]
    fn a_mistake_in_it_is_told_with_its_line() {
        let of = |from: &str, to: &str| wrong(&GOOD.replace(from, to));
        for (e, says) in [
            (of("format = 1\n", ""), "begins with format = 1"),
            (of("format = 1", "format = 2"), "line 1"),
            (of("name = \"Graphics card\"\n", ""), "needs name ="),
            (of("Graphics card", " "), "line 2"),
            (of("Graphics card", &"x".repeat(41)), "at most 40 letters"),
            (of("run = \"python\"\n", ""), "needs run ="),
            (of("run", "runs"), "Did you mean \"run\"?"),
            (of("[\"gpu.py\", \"a b\"]", "7"), "line 4"),
            (of("args", "admin = true\nargs"), "no setting \"admin\""),
            (wrong(&format!("{GOOD}every = 1")), "from 5 to 86400"),
        ] {
            assert!(e.contains(says), "{says}: {e}");
        }
        assert!(HelperFile::read(&Ok(vec![b' '; MAX_HELPER_BYTES + 1])).is_err());
        assert!(HelperFile::read(&Err("gone".into())).is_err());
    }

    #[test]
    fn nothing_in_a_command_can_hide_from_the_question() {
        for odd in ["\\n", "\\u202e", "\\u200b", "\\u00a0", "\\u0000", "\\uFEFF", "\\u2028"] {
            for from in ["gpu.py", "python", "Graphics"] {
                let e = wrong(&GOOD.replace(from, &format!("{from}{odd}")));
                assert!(e.contains("nobody can see"), "{odd}: {e}");
            }
        }
        assert!(wrong(&GOOD.replace("gpu.py", &"x".repeat(1000))).contains("1000 letters"));
        assert!(wrong(&GOOD.replace("\"gpu.py\",", &"\"a\",".repeat(30))).contains("at most 30"));
    }

    #[test]
    fn a_name_is_never_a_way_to_somewhere_else() {
        assert!(["gpu", "cpu-temp", "my_2", "GPU"].iter().all(|n| is_helper_name(n)));
        for bad in
            ["", ".", "..", "a/b", r"a\b", "C:", "a b", "ü", "nul", "COM1", "lpt9", "a.b", &"x".repeat(41)]
        {
            assert!(!is_helper_name(bad), "{bad}");
        }
    }
}
