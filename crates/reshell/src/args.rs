//! What was asked for on the command line, and where skins are found.
use std::path::{Path, PathBuf};

pub const HELP: &str = "\
Reshell shows panels on the screen. A skin file decides what they are.

  reshell [skin]            show a skin; without a name, the one that was chosen last
  reshell --panel [skin]    the same with the control panel open, also when Reshell is running already
  reshell --check [skin]    look for mistakes in a skin without showing it
  reshell --restore         give the Windows taskbar back and stop hiding it

A skin is the name of a folder in skins, or the path of a folder with a skin.toml.
The control panel changes skins, shows mistakes, hides or shows the taskbar, and quits. Click the icon
beside the clock, or Shift and right-click a panel.";

#[derive(Debug, PartialEq, Eq)]
pub enum Todo {
    Show {
        /// `None`: the one that was chosen last.
        skin: Option<String>,
        /// With the control panel open.
        panel: bool,
    },
    Check(String),
    Restore,
    /// Started by Reshell itself, never by a person.
    Guard,
    Help,
}

pub fn parse(args: impl Iterator<Item = String>) -> Result<Todo, String> {
    let (mut check, mut panel, mut skin) = (false, false, None);
    for a in args {
        match a.as_str() {
            "--check" => check = true,
            "--panel" => panel = true,
            "--help" | "-h" | "/?" => return Ok(Todo::Help),
            "--restore" => return Ok(Todo::Restore),
            "--guard" => return Ok(Todo::Guard),
            _ if a.starts_with('-') => return Err(format!("There is no option {a}")),
            _ if skin.is_some() => return Err("Name only one skin".into()),
            _ => skin = Some(a),
        }
    }
    Ok(if check { Todo::Check(skin.unwrap_or_else(|| "starter".into())) } else { Todo::Show { skin, panel } })
}

/// The folders called `skins`, the nearest first.
pub fn places() -> Vec<PathBuf> {
    let near = std::env::current_dir().ok().into_iter().chain(std::env::current_exe().ok());
    let mut all: Vec<PathBuf> = vec![];
    for place in near {
        all.extend(place.ancestors().map(|a| a.join("skins")).filter(|p| p.is_dir()));
    }
    all
}

/// The skin.toml meant by a name or a path. Folders called `skins` are looked for here and beside the
/// program, going up, so it works from the project and from a copied folder.
pub fn find(skin: &str) -> Result<PathBuf, String> {
    let given = Path::new(skin);
    let direct = if given.is_file() { given.to_path_buf() } else { given.join("skin.toml") };
    std::iter::once(direct)
        .chain(places().into_iter().map(|p| p.join(skin).join("skin.toml")))
        .find(|p| p.is_file())
        .and_then(|p| std::path::absolute(p).ok())
        .ok_or_else(|| format!("There is no skin \"{skin}\": no folder skins/{skin} with a skin.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Todo, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn arguments() {
        assert_eq!(p(""), Ok(Todo::Show { skin: None, panel: false }));
        assert_eq!(p("--panel"), Ok(Todo::Show { skin: None, panel: true }));
        assert_eq!(p("mine"), Ok(Todo::Show { skin: Some("mine".into()), panel: false }));
        assert_eq!(p("--check mine"), Ok(Todo::Check("mine".into())));
        assert_eq!(p("-h"), Ok(Todo::Help));
        assert_eq!(p("--restore"), Ok(Todo::Restore));
        assert!(p("--hide-taskbar").is_err() && p("a b").is_err());
    }

    #[test]
    fn the_starter_skin_is_found() {
        assert!(find("starter").unwrap().ends_with("skins/starter/skin.toml"));
        assert!(find("no such skin").is_err());
    }
}
