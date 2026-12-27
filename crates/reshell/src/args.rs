//! What was asked for on the command line, and where skins are found.
use crate::startup;
use std::path::{Path, PathBuf};

pub const HELP: &str = "\
Reshell shows panels on the screen. A skin file decides what they are.

  reshell [skins]           show these skins and no others, such as: reshell dock notes
                            without a name, all that were on the last time
  reshell --panel [skins]   the same with the control panel open, also when Reshell is running already
  reshell --check [skin]    look for mistakes in a skin without showing it
  reshell --render skin [file.png] [--open]
                            paint a picture of a skin without showing it, with made-up windows and programs.
                            --open: also the panels that a click opens
  reshell --restore         give the Windows taskbar back and stop hiding it

With RESHELL_HOME set to a folder, Reshell keeps its settings there and runs beside other copies.

A skin is the name of a folder in skins, or the path of a folder with a skin.toml.
The control panel switches skins on and off, shows mistakes, hides or shows the taskbar, and quits. Click
the icon beside the clock, or Shift and right-click a panel.";

#[derive(Debug, PartialEq, Eq)]
pub enum Todo {
    Show {
        /// None: all that were on the last time.
        skins: Vec<String>,
        /// With the control panel open.
        panel: bool,
    },
    Check(String),
    Render {
        skin: String,
        to: PathBuf,
        open: bool,
    },
    Restore,
    /// Windows starts Reshell after signing in, because the person has switched that on. See `startup.rs`.
    SignIn,
    /// Two that Reshell itself starts, never a person: the guard, and the step before it.
    Guard,
    GuardWaits,
    Help,
}

pub fn parse(args: impl Iterator<Item = String>) -> Result<Todo, String> {
    let (mut check, mut panel, mut render, mut open, mut skins) = (false, false, false, false, vec![]);
    for a in args {
        match a.as_str() {
            "--check" => check = true,
            "--panel" => panel = true,
            "--render" => render = true,
            "--open" => open = true,
            "--help" | "-h" | "/?" => return Ok(Todo::Help),
            "--restore" => return Ok(Todo::Restore),
            startup::OPTION => return Ok(Todo::SignIn),
            "--guard" => return Ok(Todo::Guard),
            "--guard-waits" => return Ok(Todo::GuardWaits),
            _ if a.starts_with('-') => return Err(format!("There is no option {a}")),
            _ => skins.push(a),
        }
    }
    if open && !render {
        return Err("--open belongs to --render".into());
    }
    if render {
        let to = match &skins[..] {
            [one] => Path::new(one).file_name().map(|n| format!("{}.png", n.to_string_lossy()).into()),
            [_, file] => Some(file.into()),
            _ => None,
        };
        let to = to.filter(|_| !check && !panel).ok_or("--render wants a skin, and the name of a picture")?;
        return Ok(Todo::Render { skin: skins.swap_remove(0), to, open });
    }
    if !check {
        return Ok(Todo::Show { skins, panel });
    }
    match &skins[..] {
        [] => Ok(Todo::Check("starter".into())),
        [one] => Ok(Todo::Check(one.clone())),
        _ => Err("--check looks at one skin at a time".into()),
    }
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
        let show = |all: &[&str], panel| {
            Ok(Todo::Show { skins: all.iter().map(|s| s.to_string()).collect(), panel })
        };
        assert_eq!(p(""), show(&[], false));
        assert_eq!(p("--panel"), show(&[], true));
        assert_eq!(p("mine"), show(&["mine"], false));
        assert_eq!(p("dock --panel notes"), show(&["dock", "notes"], true));
        assert_eq!(p("--check mine"), Ok(Todo::Check("mine".into())));
        let render = |to: &str, open| Ok(Todo::Render { skin: "a/dock".into(), to: to.into(), open });
        assert_eq!(p("--render a/dock"), render("dock.png", false));
        assert_eq!(p("--render a/dock b/c.png --open"), render("b/c.png", true));
        assert!(p("--render").is_err() && p("--render a b c").is_err() && p("dock --open").is_err());
        assert_eq!(p("-h"), Ok(Todo::Help));
        assert_eq!(p("--restore"), Ok(Todo::Restore));
        assert_eq!(p("--sign-in"), Ok(Todo::SignIn));
        assert!(p("--hide-taskbar").is_err() && p("--check a b").is_err());
    }

    #[test]
    fn the_starter_skin_is_found() {
        assert!(find("starter").unwrap().ends_with("skins/starter/skin.toml"));
        assert!(find("no such skin").is_err());
    }
}
