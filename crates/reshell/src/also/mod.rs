//! What a layout also does to the computer, when the person wants it to: the sound output with its volume, the brightness of
//! the screens, and programs that open or close. How it is done, and the way back, is in `doing.rs`. The idea is that of Scenes
//! by Matisse Duffield (https://github.com/matisseduffield/scenes, MIT).
//!
//! Invariants:
//! - What a layout does not mention stays as it is. A new layout mentions nothing.
//! - It lies in the person's own file beside the settings. No skin and no package can write it or set it off.
//! - Only a click of the person opens or closes programs. A command from outside leaves them alone.
mod doing;

use crate::controls::light::Levels;
use crate::settings::quoted;
pub use doing::Waits;
use reshell_sources::outputs::Output;
use toml::de::DeTable;

/// More than anybody wants to open at once.
pub const MOST: usize = 24;

/// A program, by what Windows calls it or by its file, as it is pinned to the bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Also {
    /// The first one is in use then. The way back can have a second one, whose volume was changed as well.
    pub sound: Vec<Output>,
    /// Only of those screens that are there.
    pub light: Levels,
    /// Those that have no window yet.
    pub open: Vec<Program>,
    /// They are asked to close, as their own cross does.
    pub close: Vec<Program>,
}

fn text(t: &DeTable, n: &str) -> Option<String> {
    Some(t.get(n)?.get_ref().as_str()?.into()).filter(|t: &String| !t.chars().any(char::is_control))
}

fn percent(t: &DeTable, n: &str) -> Option<u8> {
    let i = t.get(n)?.get_ref().as_integer()?;
    u8::from_str_radix(i.as_str(), i.radix()).ok().filter(|p| *p <= 100)
}

fn output(t: &DeTable) -> Option<Output> {
    let muted = t.get("muted").is_some_and(|m| m.get_ref().as_bool() == Some(true));
    Some(Output { id: text(t, "id")?, name: text(t, "name")?, volume: percent(t, "volume")?, muted })
}

fn program(t: &DeTable) -> Option<Program> {
    Some(Program { id: text(t, "id")?, name: text(t, "name")? })
}

/// The entries of this list that make sense. `whole` is false from then on when that is not all of them.
fn each<T>(t: &DeTable, n: &str, whole: &mut bool, one: impl Fn(&DeTable) -> Option<T>) -> Vec<T> {
    let Some(list) = t.get(n) else { return vec![] };
    let Some(list) = list.get_ref().as_array() else {
        *whole = false;
        return vec![];
    };
    let out: Vec<T> = list.iter().filter_map(|v| v.get_ref().as_table().and_then(&one)).collect();
    *whole &= out.len() == list.len() && out.len() <= MOST;
    out.into_iter().take(MOST).collect()
}

impl Also {
    pub fn is_empty(&self) -> bool {
        *self == Also::default()
    }

    /// From the table of a layout, and whether all of it makes sense.
    pub fn parse(t: &DeTable) -> (Also, bool) {
        let mut whole = true;
        let screen = |t: &DeTable| Some((text(t, "screen")?.parse().ok()?, percent(t, "level")?));
        let open = each(t, "open", &mut whole, program);
        let mut close = each(t, "close", &mut whole, program);
        // Nobody can want both. What would lose something is left out.
        close.retain(|c| open.iter().all(|o| o.id != c.id));
        let sound = each(t, "sound", &mut whole, output);
        let light = each(t, "brightness", &mut whole, screen);
        (Also { sound, light, open, close }, whole)
    }

    /// As it stands in the file.
    pub fn lines(&self) -> String {
        let list = |name: &str, all: Vec<String>| match all.is_empty() {
            true => String::new(),
            false => format!("{name} = [{}]\n", all.join(", ")),
        };
        let sound = |o: &Output| {
            let (id, name) = (quoted(&o.id), quoted(&o.name));
            format!("{{ id = {id}, name = {name}, volume = {}, muted = {} }}", o.volume, o.muted)
        };
        let light = |l: &(u64, u8)| format!("{{ screen = \"{}\", level = {} }}", l.0, l.1);
        let program = |p: &Program| format!("{{ id = {}, name = {} }}", quoted(&p.id), quoted(&p.name));
        list("sound", self.sound.iter().map(sound).collect())
            + &list("brightness", self.light.iter().map(light).collect())
            + &list("open", self.open.iter().map(program).collect())
            + &list("close", self.close.iter().map(program).collect())
    }

    /// Leave all programs as they are. False: it never touched any.
    pub fn drop_programs(&mut self) -> bool {
        let some = !self.open.is_empty() || !self.close.is_empty();
        self.open.clear();
        self.close.clear();
        some
    }

    /// Open this program along with the layout, or no longer. It is not closed by it as well.
    pub fn flip_open(&mut self, p: Program) -> Result<(), String> {
        flip(&mut self.open, &mut self.close, p)
    }
    pub fn flip_close(&mut self, p: Program) -> Result<(), String> {
        flip(&mut self.close, &mut self.open, p)
    }
}

fn flip(into: &mut Vec<Program>, out_of: &mut Vec<Program>, p: Program) -> Result<(), String> {
    if let Some(i) = into.iter().position(|o| o.id == p.id) {
        into.remove(i);
        return Ok(());
    }
    if into.len() >= MOST {
        return Err(format!("There are {MOST} programs, and that is the most."));
    }
    out_of.retain(|o| o.id != p.id);
    into.push(p);
    Ok(())
}

/// The names of all of them, for a sentence.
pub fn names(all: &[Program]) -> String {
    all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str) -> Program {
        Program { id: id.into(), name: id.to_uppercase() }
    }

    fn read(text: &str) -> (Also, bool) {
        Also::parse(DeTable::parse(text).unwrap().get_ref())
    }

    #[test]
    fn it_is_there_again() {
        let sound = Output { id: "{0.0}.{a}".into(), name: "It's \"loud\"".into(), volume: 40, muted: true };
        let all = Also {
            sound: vec![sound],
            light: vec![(u64::MAX, 60), (7, 0)],
            open: vec![p(r"C:\It's\a.exe")],
            close: vec![p("Mail!App")],
        };
        assert_eq!(read(&all.lines()), (all, true));
        assert_eq!(read(""), (Also::default(), true));
        assert_eq!(Also::default().lines(), "");
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        for bad in [
            "open = 1",
            "open = [1]",
            "open = [{ id = 'a' }]",
            "brightness = [{ screen = '7', level = 101 }]",
            "brightness = [{ screen = 'x', level = 1 }]",
            "sound = [{ id = 'a', name = 'b', volume = -1 }]",
            "sound = [{ id = 'a', name = \"b\\nc\", volume = 1 }]",
        ] {
            assert_eq!(read(bad), (Also::default(), false), "{bad}");
        }
        let (both, whole) = read("open = [{ id = 'a', name = 'A' }]\nclose = [{ id = 'a', name = 'A' }]");
        assert!(whole && both.close.is_empty() && both.open == [p("a")]);
    }

    #[test]
    fn a_program_opens_or_closes_and_never_both() {
        let mut a = Also::default();
        a.flip_open(p("a")).unwrap();
        a.flip_close(p("a")).unwrap();
        assert_eq!((&a.open[..], &a.close[..]), (&[][..], &[p("a")][..]));
        a.flip_close(p("a")).unwrap();
        assert!(a.is_empty());
        (0..MOST).for_each(|i| a.flip_open(p(&i.to_string())).unwrap());
        assert!(a.flip_open(p("one more")).is_err());
        assert!(a.drop_programs() && !a.drop_programs() && a.is_empty());
        assert_eq!(names(&[p("a"), p("b")]), "A, B");
    }
}
