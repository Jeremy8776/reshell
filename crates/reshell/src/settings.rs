//! The settings of the program itself. They are not part of a skin on purpose: people download skins, and
//! no skin may decide what happens to the taskbar.
use crate::shortcut;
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
    /// Without a file, everything has its default. A file with a mistake changes nothing either.
    pub fn read(folder: &Path) -> Result<Settings, String> {
        let file = folder.join(NAME);
        match std::fs::read_to_string(&file) {
            Ok(text) => Settings::parse(&text).map_err(|e| format!("{}: {e}", file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(format!("{} cannot be read: {e}", file.display())),
        }
    }

    fn parse(text: &str) -> Result<Settings, String> {
        let table = toml::de::DeTable::parse(text).map_err(|e| e.message().to_string())?;
        let mut out = Settings::default();
        for (name, value) in table.get_ref() {
            let value = value.get_ref();
            match name.get_ref().as_ref() {
                "hide_taskbar" => {
                    out.hide_taskbar = value.as_bool().ok_or("hide_taskbar must be true or false")?;
                }
                "skins" => {
                    let wrong = "skins must be a list of paths, such as [\"C:/skins/dock/skin.toml\"]";
                    let all = value.as_array().ok_or(wrong)?.iter();
                    let all = all.map(|v| v.get_ref().as_str().map(PathBuf::from));
                    out.skins = Some(all.collect::<Option<_>>().ok_or(wrong)?);
                }
                // From the time when only one could be on. The next change writes a list.
                "skin" => {
                    let one = value.as_str().ok_or("skin must be the path of a file")?;
                    out.skins.get_or_insert(vec![one.into()]);
                }
                "shortcut" => {
                    let all = || shortcut::ALL.iter().map(|s| s.0);
                    let known = value.as_str().filter(|v| all().any(|a| a == *v));
                    let wrong =
                        || format!("shortcut must be one of {}", all().collect::<Vec<_>>().join(", "));
                    out.shortcut = Some(known.ok_or_else(wrong)?.into());
                }
                "windows_key" => {
                    out.windows_key = value.as_bool().ok_or("windows_key must be true or false")?;
                }
                _ => return Err(format!("there is no setting {name}")),
            }
        }
        Ok(out)
    }

    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let file = folder.join(NAME);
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
        let new = folder.join("settings.new");
        std::fs::create_dir_all(folder)
            .and_then(|_| std::fs::write(&new, text))
            .and_then(|_| std::fs::rename(&new, &file))
            .map_err(|e| format!("{} cannot be written: {e}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_is_off_unless_it_is_switched_on() {
        let folder = std::env::temp_dir().join(format!("reshell-settings-{}", std::process::id()));
        assert_eq!(Settings::read(&folder), Ok(Settings::default()));
        assert_eq!(Settings::parse(""), Ok(Settings::default()));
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
        let of = |text| Settings::parse(text).unwrap().skins.unwrap();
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
            assert!(Settings::parse(text).unwrap_err().contains(part));
        }
    }

    #[test]
    fn a_skin_cannot_hide_the_taskbar() {
        for text in ["hide_taskbar = true", "[panel.a]\nhide_taskbar = true", "[data]\nhide_taskbar = true"] {
            assert!(reshell_skin::parse(text).is_err(), "{text}");
        }
    }
}
