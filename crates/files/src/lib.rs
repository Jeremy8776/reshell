//! Changes files as the person has asked: another name, another place, the Recycle Bin, a new file or folder. Windows does the
//! work (`IFileOperation`), with its own questions, its progress and its rights.
//!
//! It knows nothing about skins or about who may do what. Whoever uses it has asked for permission before.
//!
//! Invariants:
//! - Nothing is ever deleted for good. What cannot go into the Recycle Bin stays where it is, and where a name is taken
//!   the newcomer gets another one. So nothing is written over either.
//! - An order is about the file that was seen, not about its name. See `Stamp`. When the name belongs to another one, nothing is done.
//! - Only what lies in the folder of the order is changed. The folder is held while it happens, so no other one can get its place.
//! - What was done can be taken back with [`Order::Undo`], and that keeps to the same rules.
mod bin;
mod carry;
mod clip;
mod cloud;
mod compress;
mod engine;
mod link;
mod progress;
mod restore;
#[cfg(test)]
mod tests;
mod undo;
pub mod unzip;
mod zip;

pub use carry::{Fit, Keys, Way, carried, load};
use engine::{Engine, Todo};
use reshell_sources::{Held, Stamp, Start, hold, new_name, plain, start_of};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use undo::Step;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
pub use zip::Zip;

/// A folder: the one that was allowed, and the way down from there.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub root: String,
    pub inside: Vec<String>,
}

/// A file or folder as it was seen in a list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named {
    /// The way to its folder from the one of the order. Empty: it is in that one.
    pub below: Vec<String>,
    /// As it is called on the disk.
    pub file: String,
    pub stamp: Stamp,
}

#[derive(Debug, PartialEq)]
pub enum Order {
    /// `to` is the whole new name.
    Rename {
        at: Place,
        what: Named,
        to: String,
    },
    Recycle {
        at: Place,
        what: Vec<Named>,
    },
    /// Onto the clipboard. It moves when it is pasted, here or in any other program.
    Cut {
        at: Place,
        what: Vec<Named>,
    },
    /// A shortcut to each, beside it.
    Link {
        at: Place,
        what: Vec<Named>,
    },
    /// Into a ZIP file beside the first one.
    Compress {
        at: Place,
        what: Vec<Named>,
    },
    /// What is in these ZIP files, each into a new folder beside it.
    Extract {
        at: Place,
        what: Vec<Named>,
    },
    /// What is on the clipboard comes here.
    Paste {
        at: Place,
    },
    /// These files, which were carried here with the mouse.
    Bring {
        at: Place,
        files: Vec<PathBuf>,
        moves: bool,
    },
    NewFolder {
        at: Place,
    },
    /// Of one of the kinds that Windows offers, by its ending. See `reshell_sources::new_kinds`.
    NewFile {
        at: Place,
        ending: String,
    },
    /// These go out of the Recycle Bin, back to where they were. Their names are the ones that they have there.
    Restore(Vec<Named>),
    Undo(Done),
}

/// What was changed, to take it back.
#[derive(Debug, Default, PartialEq)]
pub struct Done(Vec<Step>);

impl Done {
    /// The files and folders that have another name or place now, or are new, by the names that they have now.
    pub fn there(&self) -> impl Iterator<Item = Named> {
        self.0.iter().filter_map(Step::came)
    }
}

/// What the person is asked before anything happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// The file gets another ending, so another program may open it, or none.
    Ending,
    /// Something in it is only online, and Windows has to download it first.
    Download,
}

/// Why something was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// This name belongs to another file now.
    Another(String),
    Taken(String),
    BadName,
    /// This disk has no Recycle Bin, or it is switched off, or this file is too large for it.
    NoBin(String),
    /// What is only online does not go into the bin of this PC.
    Online(String),
    /// There is no file on the clipboard.
    NothingToPaste,
    /// Windows deleted it for good although it was told not to.
    Lost(String),
    /// It was there when it was dropped, and is gone now.
    Vanished(String),
    /// The place it was in before is gone.
    NoWayBack(String),
    TooLong,
    /// The person has stopped it, or Windows could not do it and has said so itself.
    Stopped,
    /// Anything else, as a sentence.
    Other(String),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Problem::Another(n) => {
                write!(f, "\"{n}\" is another file now than the one you clicked. Nothing was changed.")
            }
            Problem::Taken(n) => write!(f, "There is something called \"{n}\" in this folder already."),
            Problem::BadName => f.write_str(
                "This cannot be a name. Leave out \\ / : * ? \" < > | and do not end it with a point.",
            ),
            Problem::NoBin(n) => write!(
                f,
                "\"{n}\" cannot go into the Recycle Bin, so it was left where it is. Its disk has none, or it is switched off \
                 or too small. To delete it for good, use Explorer."
            ),
            Problem::Online(n) => write!(
                f,
                "\"{n}\" is only online, or something in it is. That does not go into the Recycle Bin of this PC, so it was \
                 left where it is. Keep it on this device first, or delete it in Explorer."
            ),
            Problem::NothingToPaste => f.write_str("There is no file on the clipboard."),
            Problem::Lost(n) => {
                write!(
                    f,
                    "Windows has not put \"{n}\" into the Recycle Bin. It cannot be brought back from here."
                )
            }
            Problem::Vanished(n) => write!(
                f,
                "\"{n}\" is not there any more. Some programs, such as those for ZIP files, take a file away again as soon as \
                 it is dropped. Unpack it first."
            ),
            Problem::NoWayBack(n) => {
                write!(f, "\"{n}\" cannot go back, because the folder it was in is not there any more.")
            }
            Problem::TooLong => f.write_str("The way to this file is too long for Windows."),
            Problem::Stopped => f.write_str("It was stopped."),
            Problem::Other(e) => f.write_str(e),
        }
    }
}

/// How the person takes part.
pub struct Person<'a> {
    /// Whether to go on.
    pub ask: &'a dyn Fn(Question) -> bool,
    /// Windows shows its questions, its progress and its messages. Without it Windows says no by itself wherever it would ask.
    pub windows: bool,
}

/// What came of an order.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// Can be there together with a problem, when a part was done. After an undo: what could not be taken back yet, and
    /// may work another time.
    pub done: Option<Done>,
    pub problem: Option<Problem>,
}

/// Do it now, on this thread, and wait until it is over. The thread must not be used for anything else by COM.
pub fn carry_out(order: Order, person: &Person) -> Outcome {
    if let Err(e) = unsafe { OleInitialize(None) } {
        return Outcome { done: None, problem: Some(Problem::Other(e.message())) };
    }
    let mut steps = vec![];
    let problem = match order {
        Order::Rename { at, what, to } => rename(&at, &what, to.trim(), person, &mut steps),
        Order::Recycle { at, what } => recycle(&at, &what, person, &mut steps),
        Order::Cut { at, what } => cut(&at, &what),
        Order::Link { at, what } => link::link(&at, &what, &mut steps),
        Order::Compress { at, what } => compress::compress(&at, &what, person, &mut steps),
        Order::Extract { at, what } => compress::extract(&at, &what, person, &mut steps),
        Order::Paste { at } => paste(&at, person, &mut steps),
        Order::Bring { at, files, moves } => bring_carried(&at, files, moves, person, &mut steps),
        Order::NewFolder { at } => new(&at, "New folder".into(), true, person, &mut steps),
        Order::NewFile { at, ending } => new_file(&at, &ending, person, &mut steps),
        Order::Restore(what) => restore::restore(&what, person, &mut steps),
        Order::Undo(done) => undo::undo(done.0, person, &mut steps),
    };
    unsafe { OleUninitialize() };
    Outcome { done: (!steps.is_empty()).then_some(Done(steps)), problem: problem.err() }
}

type Tried = Result<(), Problem>;

fn held(at: &Place) -> Result<Held, Problem> {
    hold(&at.root, &at.inside).map_err(Problem::Other)
}

/// Where this file is now. `None`: it is gone, which the list shows by itself.
fn find(folder: &Path, n: &Named) -> Result<Option<PathBuf>, Problem> {
    if !plain(&n.file) {
        return Err(Problem::BadName);
    }
    let path = folder.join(&n.file);
    match Stamp::of(&path) {
        Ok(s) if s.same(n.stamp) => Ok(Some(path)),
        Ok(_) => Err(Problem::Another(n.file.clone())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Problem::Other(format!("Windows cannot reach \"{}\": {e}", n.file))),
    }
}

/// Files of an order that are still there, and their folders, which stay where they are for as long as this lives.
struct Found {
    paths: Vec<PathBuf>,
    folders: Vec<Held>,
}

impl Found {
    /// Without what goes along with a folder that is among them as well. That one could not go while something in it is held.
    fn outermost(mut self) -> Found {
        let whole: HashSet<PathBuf> = self.paths.iter().cloned().collect();
        self.paths.retain(|p| !p.ancestors().skip(1).any(|a| whole.contains(a)));
        let around: HashSet<&Path> = self.paths.iter().filter_map(|p| p.parent()).collect();
        self.folders.retain(|f| around.contains(f.path.as_path()));
        self
    }
}

/// All of them, or none when one is another file now.
fn find_all(at: &Place, all: &[Named]) -> Result<Found, Problem> {
    let mut folders: BTreeMap<&[String], Held> = BTreeMap::new();
    let mut paths = vec![];
    for n in all {
        let folder = match folders.entry(&n.below) {
            Entry::Occupied(f) => f.into_mut(),
            Entry::Vacant(f) => f.insert(held(&within(at, n))?),
        };
        paths.extend(find(&folder.path, n)?);
    }
    Ok(Found { paths, folders: folders.into_values().collect() })
}

/// The folder that this is in.
fn within(at: &Place, n: &Named) -> Place {
    Place { root: at.root.clone(), inside: [&at.inside[..], &n.below].concat() }
}

pub(crate) fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into()
}

fn ending(name: &str) -> Option<String> {
    name.rsplit_once('.').filter(|n| !n.0.is_empty()).map(|n| n.1.to_lowercase())
}

fn rename(at: &Place, what: &Named, to: &str, person: &Person, steps: &mut Vec<Step>) -> Tried {
    if to == what.file {
        return Ok(());
    }
    if !plain(to) {
        return Err(Problem::BadName);
    }
    let folder = held(&within(at, what))?;
    let Some(path) = find(&folder.path, what)? else { return Ok(()) };
    if !path.is_dir() && ending(&what.file) != ending(to) && !(person.ask)(Question::Ending) {
        return Ok(());
    }
    // The question may have been open for a while.
    let Some(path) = find(&folder.path, what)? else { return Ok(()) };
    // Only large and small letters can be different. Then the name is taken by the file itself.
    let itself = match Stamp::of(&folder.path.join(to)) {
        Ok(s) if s.same(what.stamp) && to.to_lowercase() == what.file.to_lowercase() => true,
        Ok(_) => return Err(Problem::Taken(to.into())),
        Err(_) => false,
    };
    let mut e = Engine::new(person.windows)?;
    e.add(Todo::Rename { what: path, to: to.into(), itself })?;
    e.run(steps)
}

fn recycle(at: &Place, what: &[Named], person: &Person, steps: &mut Vec<Step>) -> Tried {
    let mut found = find_all(at, what)?.outermost();
    into_bin(std::mem::take(&mut found.paths), person, steps)
}

pub(crate) fn into_bin(all: Vec<PathBuf>, person: &Person, steps: &mut Vec<Step>) -> Tried {
    let mut folders = HashSet::new();
    if let Some(p) = all.iter().filter(|p| folders.insert(p.parent())).find(|p| !bin::there(p)) {
        return Err(Problem::NoBin(name_of(p)));
    }
    if all.is_empty() {
        return Ok(());
    }
    if let Some(p) = all.iter().find(|p| cloud::online(p)) {
        return Err(Problem::Online(name_of(p)));
    }
    let mut e = Engine::new(person.windows)?;
    for p in all {
        e.add(Todo::Recycle(p))?;
    }
    e.run(steps)
}

fn cut(at: &Place, what: &[Named]) -> Tried {
    let found = find_all(at, what)?.outermost();
    if found.paths.is_empty() { Ok(()) } else { clip::cut(&found.paths) }
}

fn paste(at: &Place, person: &Person, steps: &mut Vec<Step>) -> Tried {
    // Looking at the clipboard first tells at once that there is nothing.
    let found = clip::look()?;
    let (moves, number) = (found.moves, found.number);
    let done = bring(at, found, person, steps);
    if moves && done.is_ok() {
        // As Explorer does: what was cut moves once.
        clip::empty(number);
    }
    done
}

fn bring_carried(
    at: &Place,
    files: Vec<PathBuf>,
    moves: bool,
    person: &Person,
    steps: &mut Vec<Step>,
) -> Tried {
    if let Some(p) = files.iter().find(|p| p.symlink_metadata().is_err()) {
        return Err(Problem::Vanished(name_of(p)));
    }
    bring(at, clip::Found { files, moves, number: 0 }, person, steps)
}

fn bring(at: &Place, mut found: clip::Found, person: &Person, steps: &mut Vec<Step>) -> Tried {
    let folder = held(at)?;
    if found.moves {
        // What is here already has nowhere to go.
        let here = |p: &PathBuf| p.parent().is_some_and(|f| same_folder(f, &folder.path));
        found.files.retain(|p| !here(p));
        if found.files.is_empty() {
            return Ok(());
        }
    }
    let fetched = |p: &PathBuf| cloud::online(p) && !(found.moves && cloud::stays(p, &folder.path));
    if found.files.iter().any(fetched) && !(person.ask)(Question::Download) {
        return Ok(());
    }
    let mut e = Engine::new(person.windows)?;
    for p in found.files {
        let to = folder.path.clone();
        e.add(if found.moves { Todo::Move { what: p, to, name: None } } else { Todo::Copy { what: p, to } })?;
    }
    e.run(steps)
}

fn new(at: &Place, name: String, folder: bool, person: &Person, steps: &mut Vec<Step>) -> Tried {
    let into = held(at)?;
    let mut e = Engine::new(person.windows)?;
    e.add(Todo::New { at: into.path.clone(), name, folder })?;
    e.run(steps)
}

fn new_file(at: &Place, ending: &str, person: &Person, steps: &mut Vec<Step>) -> Tried {
    let lost =
        || Problem::Other(format!("No program offers new files with the ending \"{ending}\" any more."));
    let begins = match start_of(ending).ok_or_else(lost)? {
        Start::Nothing => vec![],
        Start::These(all) => all,
        Start::Like(p) => std::fs::read(p).map_err(|_| lost())?,
    };
    new(at, new_name(ending), false, person, steps)?;
    // Windows has found a free name for it.
    if let Some(p) = steps.iter().find_map(Step::made).filter(|_| !begins.is_empty()) {
        std::fs::write(p, begins)
            .map_err(|e| Problem::Other(format!("The new file is there, but it stayed empty: {e}")))?;
    }
    Ok(())
}

/// Whether both ways lead to one folder.
fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((Stamp::of(a), Stamp::of(b)), (Ok(x), Ok(y)) if x == y)
}
