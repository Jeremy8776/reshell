//! The settings of the program itself. They are not part of a skin on purpose: people download skins, and
//! no skin may decide what happens to the taskbar.
use crate::shortcut;
use crate::store::{self, broken_name, line};
use std::path::{Path, PathBuf};

const NAME: &str = "settings.toml";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub hide_taskbar: bool,
    /// The files of the skins that are on, in the order in which they were switched on. `None`: nobody has said
    /// anything yet, so the starter skin. An empty list means that all were switched off.
    pub skins: Option<Vec<PathBuf>>,
    /// The keys that open a panel of the skin, by their name in `shortcut.rs`.
    pub shortcut: Option<String>,
    /// The Windows key, pressed alone, opens a panel of a skin.
    pub windows_key: bool,
}

/// Whether this is a copy beside a real setup.
pub fn trying_out() -> bool {
    std::env::var_os("RESHELL_HOME").is_some_and(|v| !v.is_empty())
}

/// Text as a TOML file writes it.
pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Where the program keeps its own files. `RESHELL_HOME` is for trying things out beside a real setup.
pub fn folder() -> PathBuf {
    let set = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    set("RESHELL_HOME")
        .or_else(|| set("LOCALAPPDATA").map(|p| p.join("Reshell")))
        .unwrap_or_else(|| std::env::temp_dir().join("Reshell"))
}

impl Settings {
    /// What the file says. Without one, everything has its default, and so has everything that makes no sense in it.
    /// An error means that Windows did not let us read it.
    pub fn read(folder: &Path) -> Result<Settings, String> {
        Settings::look(folder).map(|l| l.0)
    }

    /// The same, and what the person should know about the file.
    pub fn look(folder: &Path) -> Result<(Settings, Option<String>), String> {
        let file = folder.join(NAME);
        let bytes = match std::fs::read(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
            read => read.map_err(|e| format!("{} cannot be read: {e}", file.display()))?,
        };
        let (settings, wrong) = Settings::parse(&String::from_utf8_lossy(&bytes));
        let tell = || {
            format!(
                "There is a mistake in {}:\n\n    {}\n\nWhat is wrong has its default for now. When Reshell writes this \
                 file the next time, it keeps yours as {}.",
                file.display(),
                wrong.join("\n    "),
                broken_name(NAME)
            )
        };
        Ok((settings, (!wrong.is_empty()).then(tell)))
    }

    /// Everything that makes sense, and what does not. One wrong setting takes no other with it.
    fn parse(text: &str) -> (Settings, Vec<String>) {
        let (mut out, mut wrong) = (Settings::default(), vec![]);
        let table = match toml::de::DeTable::parse(text) {
            Ok(t) => t,
            Err(e) => {
                let at = line(text, e.span().map_or(0, |s| s.start));
                return (out, vec![format!("line {at}: {}. So no setting can be read", e.message())]);
            }
        };
        for (name, value) in table.get_ref() {
            if let Err(e) = out.set(name.get_ref(), value.get_ref()) {
                wrong.push(format!("line {}: {e}", line(text, name.span().start)));
            }
        }
        (out, wrong)
    }

    fn set(&mut self, name: &str, value: &toml::de::DeValue) -> Result<(), String> {
        let yes_or_no = || value.as_bool().ok_or(format!("{name} must be true or false"));
        match name {
            "hide_taskbar" => self.hide_taskbar = yes_or_no()?,
            "windows_key" => self.windows_key = yes_or_no()?,
            "skins" => {
                let wrong = "skins must be a list of paths, such as [\"C:/skins/dock/skin.toml\"]";
                let all = value.as_array().ok_or(wrong)?;
                let paths = all.iter().filter_map(|v| v.get_ref().as_str()).map(PathBuf::from);
                let paths: Vec<PathBuf> = paths.collect();
                let whole = paths.len() == all.len();
                self.skins = (whole || !paths.is_empty()).then_some(paths);
                return if whole { Ok(()) } else { Err(wrong.into()) };
            }
            // From the time when only one could be on. The next change writes a list.
            "skin" => {
                let one = value.as_str().ok_or("skin must be the path of a file")?;
                self.skins.get_or_insert(vec![one.into()]);
            }
            "shortcut" => {
                let all = || shortcut::ALL.iter().map(|s| s.0);
                let known = value.as_str().filter(|v| all().any(|a| a == *v));
                let wrong = || format!("shortcut must be one of {}", all().collect::<Vec<_>>().join(", "));
                self.shortcut = Some(known.ok_or_else(wrong)?.into());
            }
            _ => return Err(format!("there is no setting {name}")),
        }
        Ok(())
    }

    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let mut text = format!(
            "# Settings of Reshell itself. Skins cannot change them. Read when Reshell starts.\n\n\
             # Hide the Windows taskbar while Reshell runs. Ctrl and Esc still bring it out.\n\
             hide_taskbar = {}\n",
            self.hide_taskbar
        );
        if let Some(all) = &self.skins {
            text += "\n# The skins that are on, by their files. The first has the first right to an edge and the shortcut.\n";
            let lines = all.iter().map(|s| format!("    {},\n", quoted(&s.display().to_string())));
            let lines = lines.collect::<String>();
            text += &if all.is_empty() { "skins = []\n".into() } else { format!("skins = [\n{lines}]\n") };
        }
        if let Some(s) = &self.shortcut {
            text += "\n# The keys that open the panel of a skin with shortcut = true, such as a launcher.\n";
            text += &format!("shortcut = {}\n", quoted(s));
        }
        if self.windows_key {
            text += "\n# The Windows key alone opens the panel of a skin with windows_key = true. Ctrl and Esc still open\n";
            text += "# Windows' own Start.\nwindows_key = true\n";
        }
        store::write(folder, NAME, &text, |old| Settings::parse(old).1.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_is_off_unless_it_is_switched_on() {
        let folder = std::env::temp_dir().join(format!("reshell-settings-{}", std::process::id()));
        assert_eq!(Settings::read(&folder), Ok(Settings::default()));
        assert_eq!(Settings::parse(""), (Settings::default(), vec![]));
        let two = [r"E:\it's\\new\skin.toml", "b/\"quoted\"/skin.toml"].map(PathBuf::from).to_vec();
        for (hide_taskbar, skins) in [(true, Some(two)), (false, Some(vec![])), (false, None)] {
            let shortcut = hide_taskbar.then(|| "alt+space".to_string());
            let s = Settings { hide_taskbar, skins, shortcut, windows_key: hide_taskbar };
            s.write(&folder).unwrap();
            assert_eq!(Settings::read(&folder), Ok(s));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_with_one_skin_from_before_still_counts() {
        let of = |text| Settings::parse(text).0.skins.unwrap();
        assert_eq!(of("skin = 'a/skin.toml'"), [PathBuf::from("a/skin.toml")]);
        // A list is newer, wherever it stands.
        for text in ["skin = 'a'\nskins = ['b', 'c']", "skins = ['b', 'c']\nskin = 'a'"] {
            assert_eq!(of(text), [PathBuf::from("b"), PathBuf::from("c")]);
        }
    }

    #[test]
    fn mistakes_are_reported() {
        for (text, part) in [
            ("hide_taskbar = 1", "true or false"),
            ("skin = 1", "path"),
            ("skins = 'a'", "list"),
            ("skins = ['a', 1]", "list"),
            ("shortcut = 'win'", "alt+space"),
            ("windows_key = 'yes'", "true or false"),
            ("hide = true", "hide"),
            ("x", ""),
        ] {
            let (settings, wrong) = Settings::parse(text);
            assert!(matches!(&wrong[..], [w] if w.starts_with("line 1: ") && w.contains(part)), "{wrong:?}");
            let left = settings.skins.as_ref().map(|s| s.len());
            assert_eq!(left, (text == "skins = ['a', 1]").then_some(1), "{text}");
        }
    }

    #[test]
    fn one_wrong_setting_takes_no_other_with_it() {
        let text = "windows_key = true\nskins = ['a']\nhide_taskbar = 'yes'\nfrom_next_year = 1\nshortcut = 'alt+space'";
        let (s, wrong) = Settings::parse(text);
        assert_eq!((s.windows_key, s.hide_taskbar, s.shortcut.as_deref()), (true, false, Some("alt+space")));
        assert_eq!(s.skins, Some(vec!["a".into()]));
        let mut lines: Vec<&str> = wrong.iter().map(|w| &w[..6]).collect();
        lines.sort();
        assert_eq!(lines, ["line 3", "line 4"], "{wrong:?}");
    }

    #[test]
    fn a_file_with_a_mistake_is_kept_when_another_is_written() {
        let folder = std::env::temp_dir().join(format!("reshell-broken-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for mine in ["hide_taskbar = tru\nwindows_key = true", "windows_key = true\nnew_thing = 1"] {
            std::fs::write(folder.join(NAME), mine).unwrap();
            let (settings, problem) = Settings::look(&folder).unwrap();
            assert!(problem.unwrap().contains("settings.toml.broken"));
            // Reading alone changes nothing, so it can still be put right.
            assert_eq!(std::fs::read_to_string(folder.join(NAME)).unwrap(), mine);
            settings.write(&folder).unwrap();
            assert_eq!(std::fs::read_to_string(folder.join("settings.toml.broken")).unwrap(), mine);
            assert_eq!(Settings::look(&folder), Ok((settings, None)));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_skin_cannot_hide_the_taskbar() {
        for text in ["hide_taskbar = true", "[panel.a]\nhide_taskbar = true", "[data]\nhide_taskbar = true"] {
            assert!(reshell_skin::parse(text).is_err(), "{text}");
        }
    }
}
