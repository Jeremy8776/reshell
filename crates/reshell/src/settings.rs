//! The settings of the program itself. They are not part of a skin on purpose: people download skins, and
//! no skin may decide what happens to the taskbar.
use crate::combo::Combo;
use crate::store::{self, broken_name, line};
use crate::theme::{Pick, Picks, picks_in};
use crate::update::Version;
use crate::words;
use crate::zoom::{self, Zooms};
use std::path::{Path, PathBuf};

const NAME: &str = "settings.toml";
/// Windows itself keeps a notification for three days, unless its program says otherwise. In minutes.
const OLDEST_NOTIFICATION: u16 = 3 * 24 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub hide_taskbar: bool,
    /// Windows' own icons on the desktop.
    pub hide_desktop_icons: bool,
    /// The files of the skins that are on, in the order in which they were switched on. `None`: nobody has said
    /// anything yet, so the starter skin. An empty list means that all were switched off.
    pub skins: Option<Vec<PathBuf>>,
    /// The keys that open a panel of the skin.
    pub shortcut: Option<Combo>,
    /// The keys that open the panel of one skin only, by its file.
    pub skin_shortcuts: Vec<(PathBuf, Combo)>,
    /// The Windows key, pressed alone, opens a panel of a skin.
    pub windows_key: bool,
    /// Alt+Tab opens a panel of a skin.
    pub alt_tab: bool,
    /// Folders open in the window of a skin, in place of Explorer.
    pub replace_explorer: bool,
    /// Panels stay exactly where they are dropped, and do not snap to the grid.
    pub off_grid: bool,
    /// The lines of the grid are on every screen.
    pub grid_lines: bool,
    /// How large the person wants to see all skins, and single ones by their files.
    pub zooms: Zooms,
    /// The files of the skins that the mouse goes through.
    pub click_through: Vec<PathBuf>,
    /// The language of the control panel, such as "de". `None`: that of Windows.
    pub language: Option<String>,
    /// The first page of the control panel does not say what to do next.
    pub no_steps: bool,
    /// The file of the theme that lies over all skins.
    pub theme: Option<PathBuf>,
    /// What was picked for single skins in place of that, by their files.
    pub skin_themes: Picks,
    /// It may change the wallpaper.
    pub theme_wallpaper: bool,
    /// Whether to ask GitHub once a day for a newer Reshell. `None`: the person has not said yet, so nobody asks.
    pub look_for_updates: Option<bool>,
    /// Go online through the proxy that Windows is told to use.
    pub use_proxy: bool,
    /// After how many minutes a notification is dismissed by itself. `None`: it stays, as Windows has it.
    pub clear_notifications_after: Option<u16>,
    /// The person does not want to hear of this version again.
    pub skip_version: Option<Version>,
}

/// Text as a TOML file writes it.
pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Those that are paths, and whether all of them were.
fn paths(name: &str, value: &toml::de::DeValue) -> Result<(Vec<PathBuf>, Result<(), String>), String> {
    let wrong = || format!("{name} must be a list of paths, such as [\"C:/skins/dock/skin.toml\"]");
    let all = value.as_array().ok_or_else(wrong)?;
    let paths: Vec<PathBuf> = all.iter().filter_map(|v| v.get_ref().as_str()).map(PathBuf::from).collect();
    let whole = if paths.len() == all.len() { Ok(()) } else { Err(wrong()) };
    Ok((paths, whole))
}

/// The same as a file has it.
fn list(name: &str, all: &[PathBuf]) -> String {
    let lines = all.iter().map(|s| format!("    {},\n", quoted(&s.display().to_string())));
    let lines = lines.collect::<String>();
    if all.is_empty() { format!("{name} = []\n") } else { format!("{name} = [\n{lines}]\n") }
}

fn minutes(name: &str, value: &toml::de::DeValue) -> Result<u16, String> {
    let number = value.as_integer().and_then(|n| u16::from_str_radix(n.as_str(), n.radix()).ok());
    number
        .filter(|n| (1..=OLDEST_NOTIFICATION).contains(n))
        .ok_or_else(|| format!("{name} must be a whole number from 1 to {OLDEST_NOTIFICATION}, in minutes"))
}

fn percent(name: &str, value: &toml::de::DeValue) -> Result<u16, String> {
    let number = value.as_integer().and_then(|n| i64::from_str_radix(n.as_str(), n.radix()).ok());
    number.and_then(zoom::valid).ok_or_else(|| {
        format!("{name} must be a whole number from {} to {}, in percent", zoom::LEAST, zoom::MOST)
    })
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
            "hide_desktop_icons" => self.hide_desktop_icons = yes_or_no()?,
            "windows_key" => self.windows_key = yes_or_no()?,
            "alt_tab" => self.alt_tab = yes_or_no()?,
            "replace_explorer" => self.replace_explorer = yes_or_no()?,
            "snap_to_grid" => self.off_grid = !yes_or_no()?,
            "show_grid" => self.grid_lines = yes_or_no()?,
            "next_steps" => self.no_steps = !yes_or_no()?,
            "language" => {
                let code = value.as_str().filter(|c| words::valid(c));
                let wrong = "language must be the name of a language file, such as \"de\", or \"en\"";
                self.language = Some(code.ok_or(wrong)?.to_lowercase());
            }
            "theme_wallpaper" => self.theme_wallpaper = yes_or_no()?,
            "look_for_updates" => self.look_for_updates = Some(yes_or_no()?),
            "use_proxy" => self.use_proxy = yes_or_no()?,
            "clear_notifications_after" => self.clear_notifications_after = Some(minutes(name, value)?),
            "skip_version" => {
                let version = value.as_str().and_then(Version::of_release);
                self.skip_version =
                    Some(version.ok_or("skip_version must be the version of a release, such as \"0.2.0\"")?);
            }
            "theme" => {
                let file = value.as_str().ok_or("theme must be the path of a file")?;
                self.theme = Some(file.into());
            }
            "skins" => {
                let (all, whole) = paths(name, value)?;
                self.skins = (whole.is_ok() || !all.is_empty()).then_some(all);
                return whole;
            }
            "click_through" => {
                let whole;
                (self.click_through, whole) = paths(name, value)?;
                return whole;
            }
            // From the time when only one could be on. The next change writes a list.
            "skin" => {
                let one = value.as_str().ok_or("skin must be the path of a file")?;
                self.skins.get_or_insert(vec![one.into()]);
            }
            "shortcut" => {
                let keys = value.as_str().ok_or("it has to be a text".to_string()).and_then(Combo::parse);
                let wrong = |e| format!("shortcut must be keys such as \"ctrl+alt+k\": {e}");
                self.shortcut = Some(keys.map_err(wrong)?);
            }
            "zoom" => self.zooms.all = Some(percent("zoom", value)?),
            "skin_zoom" => {
                let all =
                    value.as_table().ok_or("skin_zoom must be a table of files with a number for each")?;
                let mut wrong = vec![];
                for (file, n) in all {
                    let file = file.get_ref();
                    match percent(&format!("the zoom of {file}"), n.get_ref()) {
                        Ok(p) => self.zooms.skins.push((PathBuf::from(&**file), p)),
                        Err(e) => wrong.push(e),
                    }
                }
                return if wrong.is_empty() { Ok(()) } else { Err(wrong.join(". ")) };
            }
            "skin_shortcuts" => {
                let all =
                    value.as_table().ok_or("skin_shortcuts must be a table of files with their keys")?;
                let mut wrong = vec![];
                for (file, keys) in all {
                    let file = file.get_ref();
                    match keys.get_ref().as_str().ok_or("it has to be a text".into()).and_then(Combo::parse) {
                        Ok(k) => self.skin_shortcuts.push((PathBuf::from(&**file), k)),
                        Err(e) => {
                            wrong.push(format!("the keys of {file} must be such as \"ctrl+alt+k\": {e}"))
                        }
                    }
                }
                return if wrong.is_empty() { Ok(()) } else { Err(wrong.join(". ")) };
            }
            "skin_themes" => {
                let wrong = "skin_themes must be a table of files, each with the path of a theme or \"none\"";
                let all = value.as_table().ok_or(wrong)?;
                let whole;
                (self.skin_themes, whole) = picks_in(all);
                return if whole { Ok(()) } else { Err(wrong.into()) };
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
        if self.hide_desktop_icons {
            text += "\n# Hide Windows' own icons on the desktop while Reshell runs. The files stay where they are.\n";
            text += "hide_desktop_icons = true\n";
        }
        if let Some(all) = &self.skins {
            text += "\n# The skins that are on, by their files. The first has the first right to an edge and the shortcut.\n";
            text += &list("skins", all);
        }
        if !self.click_through.is_empty() {
            text += "\n# The mouse goes through these skins to what is below them. Their page in the control panel has the switch.\n";
            text += &list("click_through", &self.click_through);
        }
        if let Some(theme) = &self.theme {
            text += "\n# The colours that lie over all skins that are on. The files of the skins stay as they are.\n";
            text += &format!("theme = {}\n", quoted(&theme.display().to_string()));
        }
        if self.theme_wallpaper {
            text += "\n# The theme may bring a wallpaper. Yours is given back when it goes, and when Reshell quits.\n";
            text += "theme_wallpaper = true\n";
        }
        if let Some(keys) = &self.shortcut {
            text += "\n# The keys that open the panel of a skin with shortcut = true, such as a launcher. Any keys with\n";
            text += "# win, ctrl or alt, such as \"ctrl+alt+k\".\n";
            text += &format!("shortcut = {}\n", quoted(&keys.name()));
        }
        if self.windows_key {
            text += "\n# The Windows key alone opens the panel of a skin with windows_key = true. Ctrl and Esc still open\n";
            text += "# Windows' own Start.\nwindows_key = true\n";
        }
        if self.alt_tab {
            text += "\n# Alt and Tab open the panel of a skin with alt_tab = true, in place of Windows' own.\nalt_tab = true\n";
        }
        if self.replace_explorer {
            text += "\n# Folders open in the window that a skin has for them (explorer = \"files\" in a panel), in place of Windows\n";
            text += "# Explorer. What that cannot show, and everything when Reshell does not run, still opens in Explorer.\n";
            text += "replace_explorer = true\n";
        }
        if self.off_grid {
            text += "\n# Panels that you drag stay exactly where you drop them. Without this line they snap to a grid.\nsnap_to_grid = false\n";
        }
        if self.grid_lines {
            text += "\n# The lines of the grid are on every screen.\nshow_grid = true\n";
        }
        if let Some(p) = self.zooms.all {
            text += &format!(
                "\n# How large all skins are, in percent, from {} to {}. A skin with a line in [skin_zoom] has its own.\n",
                zoom::LEAST,
                zoom::MOST
            );
            text += &format!("zoom = {p}\n");
        }
        if let Some(code) = &self.language {
            text += "\n# The language of the control panel. Without this line it is that of Windows, or English.\n";
            text += &format!("language = {}\n", quoted(code));
        }
        if self.no_steps {
            text +=
                "\n# The first page of the control panel does not say what to do next.\nnext_steps = false\n";
        }
        if let Some(look) = self.look_for_updates {
            text += "\n# Ask GitHub once a day whether there is a newer Reshell. Without this line Reshell asks you first.\n";
            text += &format!("look_for_updates = {look}\n");
        }
        if self.use_proxy {
            text += "\n# Go online through the proxy that Windows is told to use. The proxy sees every host that is asked, and Reshell\n";
            text += "# cannot see where a name leads behind it.\nuse_proxy = true\n";
        }
        if let Some(n) = self.clear_notifications_after {
            text += "\n# Dismiss each notification after so many minutes, also in Windows' own notification centre. Without this line they stay.\n";
            text += &format!("clear_notifications_after = {n}\n");
        }
        if let Some(v) = self.skip_version {
            text += &format!("\n# Say nothing about this version.\nskip_version = \"{v}\"\n");
        }
        // Last, because everything below the name of a table belongs to it.
        if !self.skin_shortcuts.is_empty() {
            text += "\n# Keys that open the panel of one skin only, by its file.\n[skin_shortcuts]\n";
            let one = |(f, k): &(PathBuf, Combo)| {
                format!("{} = {}\n", quoted(&f.display().to_string()), quoted(&k.name()))
            };
            text += &self.skin_shortcuts.iter().map(one).collect::<String>();
        }
        if !self.zooms.skins.is_empty() {
            text += "\n# How large single skins are, by their files, in percent.\n[skin_zoom]\n";
            let one = |(f, p): &(PathBuf, u16)| format!("{} = {p}\n", quoted(&f.display().to_string()));
            text += &self.zooms.skins.iter().map(one).collect::<String>();
        }
        if !self.skin_themes.is_empty() {
            text += "\n# The colours of single skins, by their files: the file of a theme, or \"none\" for those of the skin itself.\n";
            text += "[skin_themes]\n";
            let one = |(f, p): &(PathBuf, Pick)| {
                format!("{} = {}\n", quoted(&f.display().to_string()), quoted(&p.text()))
            };
            text += &self.skin_themes.iter().map(one).collect::<String>();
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
            let shortcut = hide_taskbar.then(|| Combo::parse("ctrl+alt+k").unwrap());
            let own = |f: &str| (PathBuf::from(f), Combo::parse("alt+f1").unwrap());
            let skin_shortcuts =
                if hide_taskbar { vec![own(r"C:\my skins\a.b\skin.toml"), own("b")] } else { vec![] };
            let skins_said = skins.is_some();
            let s = Settings {
                hide_taskbar,
                hide_desktop_icons: hide_taskbar,
                skins,
                shortcut,
                skin_shortcuts,
                windows_key: hide_taskbar,
                alt_tab: hide_taskbar,
                replace_explorer: hide_taskbar,
                off_grid: hide_taskbar,
                grid_lines: hide_taskbar,
                click_through: if hide_taskbar { vec!["a/skin.toml".into()] } else { vec![] },
                zooms: Zooms {
                    all: hide_taskbar.then_some(125),
                    skins: if hide_taskbar {
                        vec![(r"C:\my skins\a.b\skin.toml".into(), 50)]
                    } else {
                        vec![]
                    },
                },
                language: hide_taskbar.then(|| "pt-br".into()),
                no_steps: hide_taskbar,
                theme: hide_taskbar.then(|| r"E:\it's\themes\paper\theme.toml".into()),
                skin_themes: if hide_taskbar {
                    vec![
                        (r"C:\my skins\a.b\skin.toml".into(), Pick::File(r"C:\it's\theme.toml".into())),
                        ("b".into(), Pick::Own),
                    ]
                } else {
                    vec![]
                },
                theme_wallpaper: hide_taskbar,
                use_proxy: hide_taskbar,
                clear_notifications_after: hide_taskbar.then_some(OLDEST_NOTIFICATION),
                look_for_updates: skins_said.then_some(hide_taskbar),
                skip_version: Version::parse("0.2.0").filter(|_| hide_taskbar),
            };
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
            ("hide_desktop_icons = 'yes'", "true or false"),
            ("skin = 1", "path"),
            ("skins = 'a'", "list"),
            ("skins = ['a', 1]", "list"),
            ("shortcut = 'win'", "ctrl+alt+k"),
            ("shortcut = 'ctrl+c'", "need Ctrl + C"),
            ("shortcut = 1", "a text"),
            ("skin_shortcuts = 1", "a table"),
            ("skin_shortcuts = { 'a' = 'win' }", "the keys of a"),
            ("windows_key = 'yes'", "true or false"),
            ("replace_explorer = 1", "true or false"),
            ("alt_tab = 1", "true or false"),
            ("snap_to_grid = 8", "true or false"),
            ("show_grid = 8", "true or false"),
            ("theme_wallpaper = 1", "true or false"),
            ("click_through = true", "list"),
            ("click_through = ['a', 1]", "list"),
            ("zoom = 40", "50 to 300"),
            ("zoom = 1.5", "whole number"),
            ("zoom = '100'", "whole number"),
            ("skin_zoom = 100", "a table"),
            ("skin_zoom = { 'a' = 301 }", "the zoom of a"),
            ("use_proxy = 'yes'", "true or false"),
            ("clear_notifications_after = 0", "1 to 4320"),
            ("clear_notifications_after = 4321", "1 to 4320"),
            ("clear_notifications_after = -5", "whole number"),
            ("clear_notifications_after = '1h'", "in minutes"),
            ("look_for_updates = 'daily'", "true or false"),
            ("language = '../de'", "language file"),
            ("skip_version = 'new'", "0.2.0"),
            ("skip_version = 2", "0.2.0"),
            // Neither would be the same after the next writing.
            ("skip_version = '0.2.0-beta'", "0.2.0"),
            ("skip_version = '0.2.0+5'", "0.2.0"),
            ("theme = true", "path"),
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
        assert_eq!((s.windows_key, s.hide_taskbar), (true, false));
        assert_eq!(s.shortcut, Combo::parse("alt+space").ok());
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
    fn a_skin_cannot_hide_the_taskbar_or_the_icons_or_change_the_wallpaper() {
        for name in [
            "hide_taskbar",
            "hide_desktop_icons",
            "theme_wallpaper",
            "look_for_updates",
            "clear_notifications_after",
        ] {
            for table in ["", "[panel.a]\n", "[data]\n"] {
                let text = format!("{table}{name} = true");
                assert!(reshell_skin::parse(&text).is_err(), "{text}");
            }
        }
    }
}
