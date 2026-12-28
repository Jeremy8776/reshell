//! Files that are carried with the mouse: what a program gets that they are dropped on, and what dropping them into one of
//! our folders would do.
//!
//! Invariant: whoever lets go of files here never hears that they were moved, see [`Way`]. Some programs delete what they
//! gave away when they hear that, and only we know whether it has really arrived.
use crate::{Named, Place, Problem, clip, find_all, held, same_folder};
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::GetVolumePathNameW;
use windows::Win32::System::Com::IDataObject;
use windows::core::HSTRING;

/// What happens to files that are let go over a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Copy,
    Move,
}

/// The keys that are held meanwhile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// How some files and a folder stand to each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    /// All of them are in it already.
    here: bool,
    /// It is one of them, or inside one of them.
    itself: bool,
    /// They are on one disk, so moving is quick.
    disk: bool,
}

/// These files as any program understands them. `Err` when one of them is another file by now.
pub fn load(at: &Place, what: &[Named]) -> Result<IDataObject, Problem> {
    let folder = held(at)?;
    match find_all(&folder.path, what)? {
        all if all.is_empty() => {
            Err(Problem::Vanished(what.first().map_or(String::new(), |n| n.file.clone())))
        }
        all => clip::object(&all),
    }
}

/// The files in what another program gives us. Empty: there are none on a disk.
pub fn carried(d: &IDataObject) -> Vec<PathBuf> {
    clip::read(d, 0).map_or(vec![], |f| f.files)
}

impl Fit {
    /// `None`: there is no such folder, or nothing to put into it.
    pub fn of(files: &[PathBuf], to: &Place) -> Option<Fit> {
        let folder = held(to).ok()?.path;
        let mut parents: Vec<&Path> = files.iter().filter_map(|f| f.parent()).collect();
        parents.dedup();
        let first = files.first()?;
        let small = |p: &Path| p.to_string_lossy().to_lowercase();
        let around: Vec<String> = folder.ancestors().map(small).collect();
        Some(Fit {
            here: parents.iter().all(|p| same_folder(p, &folder)),
            itself: files.iter().any(|f| around.contains(&small(f))),
            disk: disk(first).is_some_and(|d| disk(&folder) == Some(d)),
        })
    }

    /// What letting go does, as in Explorer: on the same disk it moves, elsewhere it copies. Ctrl copies and Shift moves.
    /// `copy` and `moves` are what the other side lets us do.
    pub fn way(self, k: Keys, copy: bool, moves: bool) -> Option<Way> {
        // Explorer would make a shortcut, which we do not.
        if self.itself || k.alt || k.ctrl && k.shift {
            return None;
        }
        let way = match (k.ctrl, k.shift) {
            (true, _) => Way::Copy,
            (_, true) => Way::Move,
            _ if self.here || moves && (self.disk || !copy) => Way::Move,
            _ => Way::Copy,
        };
        match way {
            Way::Copy => copy.then_some(way),
            // What is here already has nowhere to go.
            Way::Move => (moves && !self.here).then_some(way),
        }
    }
}

/// The root of the disk or the share.
fn disk(p: &Path) -> Option<String> {
    let mut root = [0u16; 300];
    unsafe { GetVolumePathNameW(&HSTRING::from(p), &mut root) }.ok()?;
    let end = root.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&root[..end]).to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_moves_and_copies_as_explorer_does() {
        let k = |ctrl, shift| Keys { ctrl, shift, alt: false };
        let (near, far) = (Fit { disk: true, ..Fit::default() }, Fit::default());
        let (copy, moves) = (Some(Way::Copy), Some(Way::Move));
        assert_eq!([near, far].map(|f| f.way(k(false, false), true, true)), [moves, copy]);
        assert_eq!([near, far].map(|f| f.way(k(true, false), true, true)), [copy, copy]);
        assert_eq!([near, far].map(|f| f.way(k(false, true), true, true)), [moves, moves]);
        // The other side has the last word.
        assert_eq!([near, far].map(|f| f.way(k(false, false), true, false)), [copy, copy]);
        assert_eq!([near, far].map(|f| f.way(k(false, false), false, true)), [moves, moves]);
        assert_eq!(near.way(k(false, true), true, false), None, "no moving when it may not");
        assert_eq!(near.way(k(true, false), false, true), None);
        assert_eq!(near.way(k(true, true), true, true), None, "a shortcut");
        assert_eq!(near.way(Keys { alt: true, ..Keys::default() }, true, true), None);
        // In its own folder there is only copying, and that has to be meant.
        let here = Fit { here: true, disk: true, itself: false };
        assert_eq!([k(false, false), k(true, false)].map(|k| here.way(k, true, true)), [None, copy]);
        assert_eq!(here.way(k(false, false), true, false), None);
        assert_eq!(Fit { itself: true, ..near }.way(k(true, false), true, true), None);
    }
}
