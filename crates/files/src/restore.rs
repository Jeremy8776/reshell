//! Putting things back that lie in the Recycle Bin, whoever put them there.
//!
//! Invariants:
//! - Each goes to where Windows says that it was, and nowhere else. When its name is taken there, it gets another one.
//! - A folder that is not there any more is made again, as Explorer does.
use crate::engine::{Engine, Todo};
use crate::undo::Step;
use crate::{Named, Person, Problem, Tried, bin, name_of};
use reshell_sources::{Stamp, came_from};
use std::path::PathBuf;

pub(crate) fn restore(what: &[Named], person: &Person, steps: &mut Vec<Step>) -> Tried {
    let mut e = Engine::new(person.windows)?;
    let mut all: Vec<PathBuf> = vec![];
    for n in what {
        let (now, before) = came_from(&n.file).map_err(Problem::Other)?;
        match Stamp::of(&now) {
            Ok(s) if s.same(n.stamp) => {}
            Ok(_) => return Err(Problem::Another(name_of(&before))),
            // Somebody else was faster, which the list shows by itself.
            Err(_) => continue,
        }
        let lost = || Problem::NoWayBack(name_of(&before));
        let to = before.parent().ok_or_else(lost)?.to_path_buf();
        std::fs::create_dir_all(&to).map_err(|_| lost())?;
        e.add(Todo::Move { what: now.clone(), to, name: Some(name_of(&before)) })?;
        all.push(now);
    }
    let mut did = vec![];
    let went = e.run(&mut did);
    all.iter().for_each(|p| bin::tidy(p));
    // Taking this back puts them into the bin again, as with anything that came into a folder.
    steps.extend(did.into_iter().map(|s| match s {
        Step::Moved { now, stamp, .. } => Step::Made { now, stamp },
        s => s,
    }));
    went
}
