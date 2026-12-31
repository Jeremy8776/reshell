//! What another program can tell Reshell with `reshell --do`, as pure text: reading a command, finding what a name means, and how many
//! there may be. See `docs/COMMANDS.md`, and `commanding.rs` for the way that they take.
//!
//! Any program of the person can send one. So there is nothing here that allows something, answers a question, starts a program, presses
//! a button of a skin, calls a script or reads anything. A new command has to keep to that.
use reshell_skin::Switch;
use std::time::Instant;

/// In letters. No name of anything is that long.
pub const LONGEST: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Open or close this panel of a skin that is on. `None`: the one that its shortcut opens.
    Panel {
        to: Switch,
        skin: String,
        panel: Option<String>,
    },
    Skin {
        on: bool,
        skin: String,
    },
    Layout(String),
    /// `None`: each skin has its own colours.
    Theme(Option<String>),
}

pub const FORMS: &str = "\
  open launcher             what the shortcut of this skin opens. Also close and toggle
  open bubble.today         a skin and one of its panels
  switch on dock            also switch off
  layout Work
  theme obsidian            theme none gives each skin its own colours";

/// Capitals do not count in the words, and neither do they in names.
pub fn parse(text: &str) -> Result<Command, String> {
    let wrong = |what: &str| Err(format!("{what} A command is one of these:\n{FORMS}"));
    if text.chars().count() > LONGEST {
        return Err(format!("A command has at most {LONGEST} letters."));
    }
    if text.contains(char::is_control) {
        return Err("There is something in this command that is no letter.".into());
    }
    let (verb, rest) = split(text);
    if verb.is_empty() {
        return wrong("There is no command.");
    }
    let named = |what: &str| if rest.is_empty() { Err(what.to_string()) } else { Ok(rest.to_string()) };
    let to = match &verb.to_lowercase()[..] {
        "open" => Switch::On,
        "close" => Switch::Off,
        "toggle" => Switch::Flip,
        "switch" => {
            let (way, skin) = split(rest);
            let on = match &way.to_lowercase()[..] {
                "on" => true,
                "off" => false,
                _ => return Err("switch wants on or off, and a skin, such as: switch on dock".into()),
            };
            if skin.is_empty() {
                return Err(format!("switch {} wants a skin, such as: switch {0} dock", way.to_lowercase()));
            }
            return Ok(Command::Skin { on, skin: skin.into() });
        }
        "layout" => {
            return named("layout wants the name of a layout, such as: layout Work").map(Command::Layout);
        }
        "theme" => {
            let name = named("theme wants the name of a theme, such as: theme obsidian. Or: theme none")?;
            return Ok(Command::Theme(Some(name).filter(|n| !n.eq_ignore_ascii_case("none"))));
        }
        _ => return wrong(&format!("There is no command {verb}.")),
    };
    // The name of a skin can have a dot, that of a panel cannot.
    match rest.rsplit_once('.').map(|(s, p)| (s.trim(), p.trim())) {
        None if !rest.is_empty() => Ok(Command::Panel { to, skin: rest.into(), panel: None }),
        Some((skin, panel)) if !skin.is_empty() && !panel.is_empty() => {
            Ok(Command::Panel { to, skin: skin.into(), panel: Some(panel.into()) })
        }
        _ => Err(format!(
            "{0} wants a skin, or a skin and one of its panels, such as: {0} bubble.today. reshell --list names them.",
            verb.to_lowercase()
        )),
    }
}

/// The first word, and what comes after it.
fn split(text: &str) -> (&str, &str) {
    let text = text.trim();
    text.split_once(char::is_whitespace).map_or((text, ""), |(a, b)| (a, b.trim()))
}

/// What something can be called in a command. The first kind of name that fits decides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    /// Such as `dock`, or `neon/clock` for a skin of a pack.
    pub id: String,
    /// The folder alone.
    pub folder: String,
    /// What it calls itself. Empty when nobody has looked.
    pub title: String,
    /// The whole way to its folder. Two skins in different places can have the same of everything else.
    pub place: String,
}

/// Which of these is meant. `None`: none of them. The error: it could be several.
pub fn meant(all: &[Names], name: &str) -> Result<Option<usize>, String> {
    let plain = |a: &str| a.replace('\\', "/").to_lowercase();
    let same = |a: &str| !a.is_empty() && plain(a) == plain(name);
    let kinds: [fn(&Names) -> &str; 4] = [|n| &n.id, |n| &n.folder, |n| &n.title, |n| &n.place];
    for kind in kinds {
        let fits: Vec<usize> = (0..all.len()).filter(|i| same(kind(&all[*i]))).collect();
        match fits[..] {
            [] => {}
            [one] => return Ok(Some(one)),
            _ => {
                let mut ids: Vec<&str> = fits.iter().map(|i| &all[*i].id[..]).collect();
                if (1..ids.len()).any(|i| ids[..i].contains(&ids[i])) {
                    ids = fits.iter().map(|i| &all[*i].place[..]).collect();
                }
                return Err(format!("{name} can be one of several: {}.", ids.join(", ")));
            }
        }
    }
    Ok(None)
}

/// So many at once, and so many a second after that. A key that is held down sends about thirty a second.
const AT_ONCE: f32 = 10.0;
const A_SECOND: f32 = 5.0;

/// Nobody can keep Reshell busy with commands.
#[derive(Debug, Default)]
pub struct Rate {
    used: f32,
    last: Option<Instant>,
}

impl Rate {
    pub const fn new() -> Rate {
        Rate { used: 0.0, last: None }
    }
    /// Whether there is room for one more now.
    pub fn take(&mut self, now: Instant) -> bool {
        let since = self.last.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
        self.used = (self.used - since * A_SECOND).max(0.0);
        self.last = Some(now);
        let room = self.used + 1.0 <= AT_ONCE;
        if room {
            self.used += 1.0;
        }
        room
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn every_command_is_read() {
        let panel = |to, skin: &str, panel: &str| {
            Ok(Command::Panel { to, skin: skin.into(), panel: Some(panel.into()) })
        };
        assert_eq!(parse("open launcher.search"), panel(Switch::On, "launcher", "search"));
        let whole = Command::Panel { to: Switch::Flip, skin: "my launcher".into(), panel: None };
        assert_eq!(parse("toggle my launcher"), Ok(whole));
        assert_eq!(parse("  CLOSE   neon/clock.main "), panel(Switch::Off, "neon/clock", "main"));
        assert_eq!(parse("toggle My skin 1.2.main"), panel(Switch::Flip, "My skin 1.2", "main"));
        assert_eq!(parse("switch on dock"), Ok(Command::Skin { on: true, skin: "dock".into() }));
        assert_eq!(parse("Switch OFF my dock"), Ok(Command::Skin { on: false, skin: "my dock".into() }));
        assert_eq!(parse("layout At work"), Ok(Command::Layout("At work".into())));
        assert_eq!(parse("theme obsidian"), Ok(Command::Theme(Some("obsidian".into()))));
        assert_eq!(parse("theme None"), Ok(Command::Theme(None)));
    }

    #[test]
    fn whatever_else_is_refused_with_a_reason() {
        for (wrong, says) in [
            ("", "no command"),
            ("open", "bubble.today"),
            ("open .search", "one of its panels"),
            ("open launcher.", "one of its panels"),
            ("switch dock", "on or off"),
            ("switch on", "wants a skin"),
            ("layout ", "wants the name"),
            ("theme", "wants the name"),
            ("start notepad", "no command start"),
            ("run hello", "no command run"),
            ("allow dock", "no command allow"),
            ("open a\0b.c", "no letter"),
            ("open a.b\nswitch off a", "no letter"),
        ] {
            let e = parse(wrong).expect_err(wrong);
            assert!(e.contains(says), "{wrong}: {e}");
        }
        assert!(parse(&format!("layout {}", "x".repeat(LONGEST))).unwrap_err().contains("at most"));
    }

    #[test]
    fn a_name_means_one_thing() {
        let one = |id: &str, title: &str| Names {
            id: id.into(),
            folder: id.rsplit('/').next().unwrap().into(),
            title: title.into(),
            place: format!(r"C:\skins\{id}"),
        };
        let all = [
            one("dock", "Dock"),
            one("neon/dock", "Neon"),
            one("neon/clock", "Time"),
            one("ice/clock", "Time"),
        ];
        assert_eq!(meant(&all, "Dock"), Ok(Some(0)), "the one that is not in a pack");
        assert_eq!(meant(&all, r"neon\dock"), Ok(Some(1)));
        assert_eq!(meant(&all, "neon"), Ok(Some(1)), "what it calls itself");
        assert_eq!(meant(&all, "clock"), Err("clock can be one of several: neon/clock, ice/clock.".into()));
        assert!(meant(&all, "time").is_err());
        assert_eq!(meant(&all, "../dock"), Ok(None));
        assert_eq!(meant(&[Names::default()], ""), Ok(None));
    }

    #[test]
    fn two_skins_with_all_names_the_same_are_told_apart_by_their_places() {
        let one = |place: &str| Names {
            id: "dock".into(),
            folder: "dock".into(),
            title: "Dock".into(),
            place: place.into(),
        };
        let all = [one(r"C:\a\dock"), one(r"D:\b\dock")];
        assert_eq!(meant(&all, "dock"), Err(r"dock can be one of several: C:\a\dock, D:\b\dock.".into()));
        assert_eq!(meant(&all, r"d:\b\dock"), Ok(Some(1)));
        assert_eq!(meant(&all, "C:/a/dock"), Ok(Some(0)));
    }

    #[test]
    fn nobody_can_send_without_end() {
        let (mut r, t) = (Rate::new(), Instant::now());
        assert_eq!((0..50).filter(|_| r.take(t)).count(), 10);
        assert!(!r.take(t + Duration::from_millis(100)));
        assert!(r.take(t + Duration::from_millis(300)));
        // One more for each fifth of a second, however often somebody asks.
        let later = |ms: u64| t + Duration::from_millis(300 + ms);
        assert_eq!((1..=1000).filter(|ms| r.take(later(*ms))).count(), 5);
        assert_eq!((0..50).filter(|_| r.take(later(60_000))).count(), 10);
    }
}
