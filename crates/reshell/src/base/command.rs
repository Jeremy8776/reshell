//! `reshell --base`: what the base of a skin has changed, and taking it over, for makers and their scripts. With the folder of a pack it
//! does the same for each skin in it.
use super::find::{Changed, State, look};
use super::plan::{follow, plan};
use super::tell::{clean, told};
use super::{is_record, record};
use crate::own::packs;
use crate::{args, home, terminal};
use std::path::{Path, PathBuf};

/// What to do with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Look,
    Update,
    /// Follow this skin from now on.
    On(String),
}

/// How it went. In the order of what counts more for several skins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Went {
    /// It follows none, so there is nothing to say about it.
    Free,
    UpToDate,
    Waiting,
    Fault,
}

/// 0: up to date, 2: there is something new, 1: something is in the way.
pub fn run(name: &str, what: &What) -> u8 {
    let done = args::find_folder(name)
        .and_then(|folder| go(&folder, what, &home::folder(), &mut |t| terminal::say(t)));
    match done {
        Ok(Went::Free | Went::UpToDate) => 0,
        Ok(Went::Waiting) => 2,
        Ok(Went::Fault) => 1,
        Err(e) => {
            terminal::complain(e);
            1
        }
    }
}

/// `out` gets what there is to say.
pub fn go(folder: &Path, what: &What, own: &Path, out: &mut dyn FnMut(String)) -> Result<Went, String> {
    let skin = folder.join("skin.toml");
    if skin.is_file() {
        let went = one(&skin, what, own, out);
        return match went {
            Ok(Went::Free) => Err(format!(
                "{} follows no base. A copy that you make in the control panel follows what it was made from. For one that \
                 you have already, say which with --on, such as: reshell --base {} --on dock",
                skin.display(),
                folder.file_name().unwrap_or_default().to_string_lossy()
            )),
            went => went,
        };
    }
    if matches!(what, What::On(_)) {
        return Err("--on is for one skin at a time. Each skin of a pack has a base of its own.".into());
    }
    let mut all: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.retain(|f| !is_record(f) && f.join("skin.toml").is_file());
    all.sort();
    let mut worst = Went::Free;
    for (i, f) in all.iter().enumerate() {
        if i > 0 {
            out(String::new());
        }
        let went = one(&f.join("skin.toml"), what, own, out).unwrap_or_else(|e| {
            out(format!("{}\n{e}", f.display()));
            Went::Fault
        });
        if went == Went::Free {
            out(format!("{}\nFollows no base.", f.display()));
        }
        worst = worst.max(went);
    }
    match worst {
        Went::Free => Err("No skin in this folder follows a base.".into()),
        went => Ok(went),
    }
}

fn one(skin: &Path, what: &What, own: &Path, out: &mut dyn FnMut(String)) -> Result<Went, String> {
    if let What::On(base) = what {
        return on(skin, base, own, out);
    }
    let (r, c) = match look(skin) {
        State::Free => return Ok(Went::Free),
        State::Fault(why) => return Err(why),
        State::Same(r) => (r, None),
        State::Changed(c) => (c.old.record.clone(), Some(c)),
    };
    out(format!(
        "{}\nFollows {}, as it was with Reshell {}.",
        skin.display(),
        clean(&r.called()),
        clean(&r.reshell)
    ));
    let Some(c) = c else {
        out("The base has not changed since.".into());
        return Ok(Went::UpToDate);
    };
    if *what == What::Update { update(skin, &c, own, out) } else { news(skin, &c, out) }
}

fn news(skin: &Path, c: &Changed, out: &mut dyn FnMut(String)) -> Result<Went, String> {
    out("The base has changed since.".into());
    let folder = skin.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
    out(told(&plan(skin, c)?));
    out(format!("Take it over with: reshell --base {folder} --update"));
    Ok(Went::Waiting)
}

fn update(skin: &Path, c: &Changed, own: &Path, out: &mut dyn FnMut(String)) -> Result<Went, String> {
    let p = plan(skin, c)?;
    let kept = p.update(own)?;
    out("The skin has the new version of its base now.".into());
    out(told(&p));
    if !p.collisions.is_empty() {
        out(format!("The places where yours stayed are in {}/{} too.", record::FOLDER, record::CONFLICTS));
    }
    out(format!("Your old files are in {}", kept.display()));
    Ok(Went::UpToDate)
}

fn on(skin: &Path, base: &str, own: &Path, out: &mut dyn FnMut(String)) -> Result<Went, String> {
    if packs::group_of(skin) == packs::Group::Default {
        return Err(
            "This skin comes with Reshell and gets better with it. Make a copy, which follows it by itself."
                .into(),
        );
    }
    let base = args::find(base)?;
    let kept = follow(skin, &base, own)?;
    out(format!(
        "{}\nFollows {} from now on, as it is today.\nWhat was different between the two before cannot be told: from here on \
         it counts as yours.",
        skin.display(),
        base.display()
    ));
    if let Some(kept) = kept {
        out(format!("What was known about its base before is in {}", kept.display()));
    }
    Ok(Went::UpToDate)
}
