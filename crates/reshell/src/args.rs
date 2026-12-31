//! What was asked for on the command line, and where skins are found.
use crate::theme::places_of;
use crate::{base, helper, package, startup, zoom};
use std::path::{Path, PathBuf};

pub const HELP: &str = "\
Reshell shows panels on the screen. A skin file decides what they are.

  reshell [skins]           show these skins and no others, such as: reshell dock notes
                            without a name, all that were on the last time
  reshell --panel [skins]   the same with the control panel open, also when Reshell is running already
  reshell file.reskin       look at a package in the control panel, where you can install it
  reshell --check [skin]    look for mistakes in a skin without showing it
  reshell --check file.reskin
                            look for mistakes in a package, and say what is in it and what it will ask for
  reshell --check languages\\fr.toml
                            look for mistakes in a language of the control panel
  reshell --pack skin [file.reskin]
                            make a package out of a skin, or out of a folder with several, to pass it on. Its pack.toml says
                            the name, author, version and licence. See docs/SHARING.md
  reshell --base skin [--update] [--on base]
                            what the skin that this one was made from has changed since, and where that collides with your
                            changes. --update: take it over. --on: follow this skin from now on. Also for a folder with several
                            skins. Exit code 0: up to date, 2: there is something new, 1: fault. See docs/BASES.md
  reshell --render skin [file.png] [--open] [--theme name] [--wallpaper file] [--zoom 150]
                            paint a picture of a skin without showing it, with made-up windows and programs.
                            --open: also the panels that a click opens. --theme: in the colours of this theme.
                            --wallpaper: on this picture in place of a plain one, to judge glass.
                            --zoom: as large as with this zoom of the person, 50 to 300 percent
  reshell --ask             ask you something for another program: takes a question as JSON, waits, and gives back the
                            word on the button that you press in a skin. See docs/ASK.md
  reshell --safe            start without skins, with the taskbar and all keys as without Reshell, and the control panel open.
                            Reshell does this by itself after it has crashed twice within five minutes
  reshell --do command      tell the Reshell that is running, from a script or a key, such as:
                            open launcher, switch on dock, layout Work, theme obsidian. See docs/COMMANDS.md
  reshell --list [--json]   name all skins with their panels, all layouts and all themes
  reshell --restore         give the Windows taskbar and the icons on the desktop back, and stop hiding them
  reshell --remove [--everything]
                            before you delete Reshell: quit it, and take back all that it has changed in Windows, such as the start
                            with Windows. --everything: also move your own skins and settings to the Recycle Bin

With RESHELL_HOME set to a folder, Reshell keeps its settings there and runs beside other copies.

A skin is the name of a folder in skins, or the path of a folder with a skin.toml. A theme is the same with themes
and theme.toml, and may also be in the folder of the skin.
The control panel switches skins on and off, chooses a theme, shows mistakes, hides or shows the taskbar and
Windows' icons on the desktop, and quits. Click the icon beside the clock, or Shift and right-click a panel.";

#[derive(Debug, PartialEq, Eq)]
pub enum Todo {
    Show {
        /// None: all that were on the last time.
        skins: Vec<String>,
        /// With the control panel open.
        panel: bool,
    },
    /// Look at this package in the control panel.
    Open(PathBuf),
    Check(String),
    Pack {
        skin: String,
        /// None: called after what it is, in the current folder.
        to: Option<PathBuf>,
    },
    /// The skin that this one was made from. See `base`.
    Base {
        skin: String,
        what: base::What,
    },
    Render {
        skin: String,
        to: PathBuf,
        open: bool,
        theme: Option<String>,
        wallpaper: Option<PathBuf>,
        /// In percent.
        zoom: u16,
    },
    Restore,
    /// Another program or a script tells the Reshell that runs to do this. See `command.rs`.
    Do(String),
    List {
        json: bool,
    },
    /// Take back everything that Reshell has changed in Windows. See `setup`.
    Remove {
        /// The skins and settings of the person go to the Recycle Bin.
        everything: bool,
    },
    /// Only the installer asks for it, before it puts this version into this folder.
    BeforeUpdate(PathBuf),
    /// Another program wants an answer from the person.
    Ask,
    /// Without skins, because something does not work. See `safe.rs`.
    Safe,
    /// Windows starts Reshell after signing in, because the person has switched that on. See `startup.rs`.
    SignIn,
    /// Windows about files, in a process of their own. Only Reshell itself starts it. See `helper`.
    ForFiles(helper::Job),
    /// Two that Reshell itself starts, never a person: the guard, and the step before it.
    Guard,
    GuardWaits,
    Help,
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Todo, String> {
    let (mut theme, mut wallpaper, mut zoom) = (None, None, None);
    let (mut check, mut panel, mut render, mut open, mut skins) = (false, false, false, false, vec![]);
    let (mut remove, mut everything) = (false, false);
    let (mut pack, mut follows, mut update, mut on) = (false, false, false, None);
    let (mut list, mut json) = (false, false);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" => check = true,
            "--panel" => panel = true,
            "--render" => render = true,
            "--pack" => pack = true,
            "--base" => follows = true,
            "--update" => update = true,
            "--on" => on = Some(args.next().ok_or("--on wants the name of the skin to follow")?),
            // Whatever follows is the command, with or without quotes around it.
            "--do" => return Ok(Todo::Do(args.collect::<Vec<_>>().join(" "))),
            "--list" => list = true,
            "--json" => json = true,
            "--open" => open = true,
            "--theme" => theme = Some(args.next().ok_or("--theme wants the name of a theme")?),
            "--wallpaper" => wallpaper = Some(args.next().ok_or("--wallpaper wants a picture")?.into()),
            "--zoom" => {
                let percent = args.next().and_then(|z| z.trim_end_matches('%').parse().ok());
                let percent = percent.and_then(zoom::valid);
                zoom = Some(percent.ok_or("--zoom wants a number of percent from 50 to 300, such as 150")?);
            }
            "--help" | "-h" | "/?" => return Ok(Todo::Help),
            "--restore" => return Ok(Todo::Restore),
            "--remove" => remove = true,
            "--everything" => everything = true,
            "--before-update" => {
                let folder = args.next().map(PathBuf::from).filter(|f| f.is_absolute());
                return folder.map(Todo::BeforeUpdate).ok_or("--before-update wants a folder".into());
            }
            "--ask" => return Ok(Todo::Ask),
            "--safe" => return Ok(Todo::Safe),
            startup::OPTION => return Ok(Todo::SignIn),
            helper::OPTION => {
                let job = args.next().and_then(|j| helper::Job::parse(&j));
                return job.map(Todo::ForFiles).ok_or("There is no such work for files".into());
            }
            "--guard" => return Ok(Todo::Guard),
            "--guard-waits" => return Ok(Todo::GuardWaits),
            _ if a.starts_with('-') => return Err(format!("There is no option {a}")),
            _ => skins.push(a),
        }
    }
    if remove || everything {
        // It moves things away, so nothing else may be meant.
        let other = check || panel || render || open || pack || list || json || follows || update;
        let given = theme.is_some() || wallpaper.is_some() || zoom.is_some() || on.is_some();
        let alone = remove && skins.is_empty() && !other && !given;
        return if alone {
            Ok(Todo::Remove { everything })
        } else {
            Err("--remove goes alone, or with --everything".into())
        };
    }
    if list {
        let alone = skins.is_empty() && !(check || panel || render || pack);
        return if alone { Ok(Todo::List { json }) } else { Err("--list names all that there is".into()) };
    }
    if json {
        return Err("--json belongs to --list".into());
    }
    if open && !render {
        return Err("--open belongs to --render".into());
    }
    if zoom.is_some() && !render {
        return Err(
            "--zoom belongs to --render. The page of a skin in the control panel has the size of one that is on"
                .into(),
        );
    }
    if wallpaper.is_some() && !render {
        return Err("--wallpaper belongs to --render".into());
    }
    if theme.is_some() && !render {
        return Err(
            "--theme belongs to --render. The control panel chooses the theme of the skins that are on"
                .into(),
        );
    }
    if follows {
        let what =
            match (update, on) {
                (false, None) => base::What::Look,
                (true, None) => base::What::Update,
                (false, Some(base)) => base::What::On(base),
                _ => return Err(
                    "--update and --on do not go together: a skin that follows something new has all of it"
                        .into(),
                ),
            };
        return match &skins[..] {
            [skin] if !(check || panel || render || pack) => Ok(Todo::Base { skin: skin.clone(), what }),
            _ => Err("--base wants one skin, or one folder with several".into()),
        };
    }
    if update || on.is_some() {
        return Err("--update and --on belong to --base".into());
    }
    if pack {
        return match &skins[..] {
            [skin, to @ ..] if to.len() < 2 && !(check || panel || render) => {
                Ok(Todo::Pack { skin: skin.clone(), to: to.first().map(PathBuf::from) })
            }
            _ => Err("--pack wants a skin, and the name of a package if you like".into()),
        };
    }
    if render {
        let to = match &skins[..] {
            [one] => Path::new(one).file_name().map(|n| format!("{}.png", n.to_string_lossy()).into()),
            [_, file] => Some(file.into()),
            _ => None,
        };
        let to = to.filter(|_| !check && !panel).ok_or("--render wants a skin, and the name of a picture")?;
        return Ok(Todo::Render {
            skin: skins.swap_remove(0),
            to,
            open,
            theme,
            wallpaper,
            zoom: zoom.unwrap_or(100),
        });
    }
    if let [one] = &skins[..]
        && !check
        && package::is_package(Path::new(one))
    {
        return Ok(Todo::Open(one.into()));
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

/// The folder of a skin or of a pack that is meant by a name or a path, looked for like a skin.
pub fn find_folder(name: &str) -> Result<PathBuf, String> {
    if let Ok(skin) = find(name) {
        return Ok(skin.parent().map(Path::to_path_buf).unwrap_or(skin));
    }
    let holds = |p: &PathBuf| {
        let mut all = std::fs::read_dir(p).into_iter().flatten().flatten();
        all.any(|e| e.path().join("skin.toml").is_file() && !base::is_record(&e.path()))
    };
    std::iter::once(PathBuf::from(name))
        .chain(places().into_iter().map(|p| p.join(name)))
        .find(holds)
        .and_then(|p| std::path::absolute(p).ok())
        .ok_or_else(|| format!("There is no skin \"{name}\", and no folder of that name with skins in it"))
}

/// The theme.toml meant by a name or a path: one that this skin or its pack brings, or else one in the folders called
/// `themes` beside those with skins.
pub fn find_theme(theme: &str, skin: &Path) -> Result<PathBuf, String> {
    let given = Path::new(theme);
    let direct = if given.is_file() { given.to_path_buf() } else { given.join("theme.toml") };
    let beside = places().into_iter().filter_map(|p| Some(p.parent()?.join("themes")));
    std::iter::once(direct)
        .chain(places_of(skin).into_iter().chain(beside).map(|p| p.join(theme).join("theme.toml")))
        .find(|p| p.is_file())
        .and_then(|p| std::path::absolute(p).ok())
        .ok_or_else(|| format!("There is no theme \"{theme}\": no folder themes/{theme} with a theme.toml, beside the skins or in this one"))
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
        let render = |to: &str, open| {
            let (skin, to) = ("a/dock".into(), to.into());
            Ok(Todo::Render { skin, to, open, theme: None, wallpaper: None, zoom: 100 })
        };
        assert_eq!(p("--render a/dock"), render("dock.png", false));
        assert_eq!(p("--render a/dock b/c.png --open"), render("b/c.png", true));
        assert!(p("--render").is_err() && p("--render a b c").is_err() && p("dock --open").is_err());
        let paper = Todo::Render {
            skin: "dock".into(),
            to: "dock.png".into(),
            open: false,
            theme: Some("paper".into()),
            wallpaper: Some("a/lake.jpg".into()),
            zoom: 150,
        };
        assert_eq!(p("--render dock --theme paper --wallpaper a/lake.jpg --zoom 150"), Ok(paper));
        assert!(["--render a --zoom", "--render a --zoom 400", "a --zoom 150"].iter().all(|a| p(a).is_err()));
        assert!(p("--render dock --wallpaper").is_err() && p("dock --wallpaper a.jpg").is_err());
        assert!(p("--render dock --theme").is_err() && p("dock --theme paper").is_err());
        let pack = |to: Option<&str>| Ok(Todo::Pack { skin: "neon".into(), to: to.map(PathBuf::from) });
        assert_eq!((p("--pack neon"), p("neon --pack a.reskin")), (pack(None), pack(Some("a.reskin"))));
        assert!(p("--pack").is_err() && p("--pack a b c").is_err() && p("--pack a --check").is_err());
        let base = |what| Ok(Todo::Base { skin: "mine".into(), what });
        assert_eq!(
            (p("--base mine"), p("mine --base --update")),
            (base(base::What::Look), base(base::What::Update))
        );
        assert_eq!(p("--base mine --on dock"), base(base::What::On("dock".into())));
        for bad in [
            "--base",
            "--base a b",
            "--base a --on",
            "--base a --update --on b",
            "a --update",
            "--base a --check",
        ] {
            assert!(p(bad).is_err(), "{bad}");
        }
        assert_eq!(p(r"C:\a\Neon_1.0.RESKIN"), Ok(Todo::Open(r"C:\a\Neon_1.0.RESKIN".into())));
        assert_eq!(p("--check a.reskin"), Ok(Todo::Check("a.reskin".into())));
        assert_eq!(p("-h"), Ok(Todo::Help));
        assert_eq!(p("--restore"), Ok(Todo::Restore));
        assert_eq!(p("--safe"), Ok(Todo::Safe));
        assert_eq!(p("--do switch on dock"), Ok(Todo::Do("switch on dock".into())));
        assert_eq!(
            parse(["--do", "open a.b"].map(String::from).into_iter()),
            Ok(Todo::Do("open a.b".into()))
        );
        assert_eq!(p("--list"), Ok(Todo::List { json: false }));
        assert_eq!(
            (p("--list --json"), p("--json --list")),
            (Ok(Todo::List { json: true }), p("--list --json"))
        );
        assert!(p("--list dock").is_err() && p("--json").is_err());
        let remove = |everything| Ok(Todo::Remove { everything });
        assert_eq!((p("--remove"), p("--everything --remove")), (remove(false), remove(true)));
        assert!(p("--everything").is_err() && p("--remove dock").is_err() && p("--remove --check").is_err());
        assert!(
            p("--remove --list").is_err()
                && p("--remove --base").is_err()
                && p("--remove --zoom 100").is_err()
        );
        assert_eq!(p(r"--before-update C:\a"), Ok(Todo::BeforeUpdate(r"C:\a".into())));
        assert!(p("--before-update").is_err() && p("--before-update a").is_err());
        assert_eq!(p("--ask"), Ok(Todo::Ask));
        assert_eq!(p("--sign-in"), Ok(Todo::SignIn));
        assert!(p("--hide-taskbar").is_err() && p("--check a b").is_err());
    }

    #[test]
    fn the_starter_skin_is_found() {
        assert!(find("starter").unwrap().ends_with("skins/starter/skin.toml"));
        assert!(find("no such skin").is_err());
        assert!(find_folder("starter").unwrap().ends_with("skins/starter"));
        assert!(find_folder("no such skin").is_err());
        let skin = find("calendar").unwrap();
        assert!(find_theme("paper", &skin).unwrap().ends_with("themes/paper/theme.toml"));
        assert!(find_theme("smoked", &skin).unwrap().ends_with("calendar/themes/smoked/theme.toml"));
        assert!(find_theme("smoked", Path::new("skins/dock/skin.toml")).is_err());
        assert!(find_theme("no such theme", &skin).is_err());
    }
}
