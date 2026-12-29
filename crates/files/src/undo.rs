//! Taking a change back. Each step says what is there now and where it was before.
use crate::engine::{Engine, Todo};
use crate::{Named, Person, Problem, Tried, bin, into_bin, name_of, same_folder};
use reshell_sources::Stamp;
use std::path::{Path, PathBuf};

/// Something that was done with one file or folder.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    /// It has another name or another place now.
    Moved { now: PathBuf, stamp: Stamp, before: PathBuf },
    /// It was not there before: a copy, or a new file or folder.
    Made { now: PathBuf, stamp: Stamp },
    /// It is in the Recycle Bin.
    Recycled { now: PathBuf, stamp: Stamp, before: PathBuf },
}

impl Step {
    fn now(&self) -> (&Path, Stamp) {
        match self {
            Step::Moved { now, stamp, .. }
            | Step::Made { now, stamp }
            | Step::Recycled { now, stamp, .. } => (now, *stamp),
        }
    }
    /// The one that came of it in a folder.
    pub fn came(&self) -> Option<Named> {
        let (now, stamp) = self.now();
        (!matches!(self, Step::Recycled { .. })).then(|| Named {
            file: name_of(now),
            stamp,
            ..Default::default()
        })
    }
    /// What is new, and where it is.
    pub fn made(&self) -> Option<&Path> {
        matches!(self, Step::Made { .. }).then(|| self.now().0).filter(|_| self.stands())
    }
    /// What Reshell put there is still there.
    fn stands(&self) -> bool {
        let (now, stamp) = self.now();
        Stamp::of(now).is_ok_and(|s| s.same(stamp))
    }
}

/// `left`: what could not be taken back, and may work another time. What is gone or was changed by others is given up.
pub(crate) fn undo(steps: Vec<Step>, person: &Person, left: &mut Vec<Step>) -> Tried {
    let all: Vec<Step> = steps.into_iter().rev().filter(Step::stands).collect();
    if all.is_empty() {
        return Err(Problem::Other(
            "What was changed last is not there any more, so nothing was taken back.".into(),
        ));
    }
    let made: Vec<PathBuf> =
        all.iter().filter(|s| matches!(s, Step::Made { .. })).map(|s| s.now().0.to_path_buf()).collect();
    let mut out = into_bin(made, person, &mut vec![]);
    let mut e = Engine::new(person.windows)?;
    for s in &all {
        let (before, todo) = match s {
            Step::Made { .. } => continue,
            Step::Moved { now, before, .. } if same_folder(&folder(now), &folder(before)) => {
                let itself = name_of(now).to_lowercase() == name_of(before).to_lowercase();
                (before, Todo::Rename { what: now.clone(), to: name_of(before), itself })
            }
            Step::Moved { now, before, .. } | Step::Recycled { now, before, .. } => {
                (before, Todo::Move { what: now.clone(), to: folder(before), name: Some(name_of(before)) })
            }
        };
        let tried =
            if folder(before).is_dir() { e.add(todo) } else { Err(Problem::NoWayBack(name_of(before))) };
        out = out.and(tried);
    }
    let mut did = vec![];
    out = out.and(e.run(&mut did));
    for s in &all {
        if let Step::Recycled { now, .. } = s {
            bin::tidy(now);
        }
    }
    // With another name of large and small letters the old one still leads there, so it has to be looked up.
    let is_back =
        |s: &Step| did.iter().any(|d| matches!(d, Step::Moved { before, .. } if before == s.now().0));
    left.extend(all.into_iter().filter(|s| s.stands() && !is_back(s)).rev());
    out
}

fn folder(p: &Path) -> PathBuf {
    p.parent().unwrap_or(p).to_path_buf()
}
