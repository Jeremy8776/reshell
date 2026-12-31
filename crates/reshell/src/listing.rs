//! `reshell --list`: which skins, panels, layouts and themes there are, for whoever writes a command or a script. As text, or as JSON for
//! programs. It reads the same files as the control panel, so it works without a Reshell that runs. That one is only asked which skins
//! are on.
use crate::commanding;
use crate::home;
use crate::layouts::Layouts;
use crate::obeying;
use crate::own::shelf;
use crate::settings::Settings;
use crate::theme;
use crate::window;
use std::fmt::Write;
use std::path::PathBuf;

#[derive(Debug, Default, PartialEq)]
struct Skin {
    id: String,
    name: String,
    on: bool,
    /// It has mistakes, so it has no panels.
    broken: bool,
    panels: Vec<String>,
    file: String,
}

#[derive(Debug, Default, PartialEq)]
struct Named {
    id: String,
    name: String,
    now: bool,
}

#[derive(Debug, Default, PartialEq)]
struct Listing {
    running: bool,
    skins: Vec<Skin>,
    layouts: Vec<Named>,
    themes: Vec<Named>,
}

pub fn run(json: bool) -> Result<(), String> {
    let all = look()?;
    print!("{}", if json { all.json() } else { all.text() });
    Ok(())
}

fn look() -> Result<Listing, String> {
    // Settings with a mistake in them still say what is right.
    let settings = Settings::look(&home::folder())?.0;
    let running = window::running();
    let said = running.then(commanding::what_is_on).flatten();
    let on: Vec<PathBuf> = said.or(settings.skins).unwrap_or_default();
    let mut places = vec![];
    let near = on.first().cloned().or_else(|| crate::args::find("starter").ok()).unwrap_or_default();
    let skin = |file: PathBuf| {
        let live = shelf::read(&file);
        let broken = live.problems().is_some();
        let its = live.skin();
        Skin {
            id: shelf::id_of(&file),
            name: if broken { String::new() } else { its.name.clone() },
            on: on.contains(&file),
            broken,
            panels: if broken { vec![] } else { its.panels.iter().map(|p| p.name.clone()).collect() },
            file: file.display().to_string(),
        }
    };
    let skins = shelf::files(&mut places, &near, &on).into_iter().map(skin).collect();
    let layouts = Layouts::read(&home::folder());
    let now = layouts.now.clone();
    let layout = |name: String| Named { id: name.clone(), now: now.as_ref() == Some(&name), name };
    let chosen = settings.theme.as_deref();
    let one =
        |t: theme::Found| Named { id: obeying::theme_id(&t), now: Some(&*t.file) == chosen, name: t.name };
    Ok(Listing {
        running,
        skins,
        layouts: layouts.all.into_iter().map(|l| layout(l.name)).collect(),
        themes: theme::list(&places, chosen).into_iter().map(one).collect(),
    })
}

/// Text for JSON, with everything that has a meaning there or that nobody can see written out.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => _ = write!(out, "\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn list(all: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = all.collect();
    if all.is_empty() { "[]".into() } else { format!("[\n    {}\n  ]", all.join(",\n    ")) }
}

impl Listing {
    fn json(&self) -> String {
        let skin = |s: &Skin| {
            let panels: Vec<String> = s.panels.iter().map(|p| quoted(p)).collect();
            format!(
                "{{\"id\": {}, \"name\": {}, \"on\": {}, \"broken\": {}, \"panels\": [{}], \"file\": {}}}",
                quoted(&s.id),
                quoted(&s.name),
                s.on,
                s.broken,
                panels.join(", "),
                quoted(&s.file)
            )
        };
        let named = |n: &Named| {
            format!("{{\"id\": {}, \"name\": {}, \"now\": {}}}", quoted(&n.id), quoted(&n.name), n.now)
        };
        format!(
            "{{\n  \"running\": {},\n  \"skins\": {},\n  \"layouts\": {},\n  \"themes\": {}\n}}\n",
            self.running,
            list(self.skins.iter().map(skin)),
            list(self.layouts.iter().map(named)),
            list(self.themes.iter().map(named))
        )
    }

    fn text(&self) -> String {
        let mut out =
            String::from(if self.running { "Reshell is running.\n" } else { "Reshell is not running.\n" });
        // Names can hold anything, and a terminal does what some signs say.
        let plain = |s: &str| s.replace(char::is_control, " ");
        let wide = self.skins.iter().map(|s| s.id.chars().count()).max().unwrap_or(0);
        out += "\nSkins, and their panels\n";
        for s in &self.skins {
            let on = if s.on { "on " } else { "off" };
            let what = if s.broken { "has mistakes".into() } else { s.panels.join(", ") };
            let _ = writeln!(out, "  {on}  {:wide$}  {}", plain(&s.id), plain(&what));
        }
        for (title, none, all) in
            [("Layouts", "You have saved none.", &self.layouts), ("Themes", "There are none.", &self.themes)]
        {
            let _ = writeln!(out, "\n{title}");
            if all.is_empty() {
                let _ = writeln!(out, "  {none}");
            }
            for n in all {
                let _ = writeln!(out, "  {}{}", plain(&n.id), if n.now { "  (now)" } else { "" });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Listing {
        let skin = |id: &str, on, panels: &[&str]| Skin {
            id: id.into(),
            name: format!("The \"{id}\""),
            on,
            broken: panels.is_empty(),
            panels: panels.iter().map(|p| p.to_string()).collect(),
            file: format!(r"C:\skins\{id}\skin.toml"),
        };
        Listing {
            running: true,
            skins: vec![skin("dock", true, &["bar", "menu"]), skin("neon/clock", false, &[])],
            layouts: vec![],
            themes: vec![Named { id: "obsidian".into(), name: "Obsidian\u{7}".into(), now: true }],
        }
    }

    #[test]
    fn programs_get_json() {
        let json = sample().json();
        assert!(json.contains(
            r#"{"id": "dock", "name": "The \"dock\"", "on": true, "broken": false, "panels": ["bar", "menu"], "file": "C:\\skins\\dock\\skin.toml"}"#
        ), "{json}");
        assert!(json.contains("\"layouts\": []") && json.contains(r#""name": "Obsidian\u0007""#), "{json}");
        assert!(json.starts_with("{\n  \"running\": true"));
    }

    #[test]
    fn a_person_gets_a_list() {
        let text = sample().text();
        assert!(text.contains("  on   dock        bar, menu\n  off  neon/clock  has mistakes\n"), "{text}");
        assert!(text.contains("You have saved none.") && text.contains("obsidian  (now)"), "{text}");
    }

    #[test]
    fn it_knows_what_is_on_the_disk() {
        let all = look().unwrap();
        let dock = all.skins.iter().find(|s| s.id == "dock").unwrap();
        assert!(!dock.broken && !dock.panels.is_empty() && dock.file.ends_with("skin.toml"));
        assert!(all.themes.iter().any(|t| t.id == "obsidian"));
    }
}
