//! Files that the person carries with the mouse, out of our panels and into them, also to and from other programs. Windows
//! does the carrying (`DoDragDrop`). `pad.rs` hears what is carried over our panels, `out.rs` carries our own away, and
//! here is decided what happens to them.
//!
//! Invariants:
//! - A program only gets to move our files when the person lets this skin change files in their folder. Else it can copy them.
//! - Reshell never deletes a file because a program says that it has taken it. Such a file stays.
//! - What is dropped here goes through the crate `files` like any other change, with the same question and the same way back.
pub mod out;
pub mod pad;

use crate::app::App;
use crate::changes::{change_in, named};
use crate::going::answers_soon;
use crate::hand::Hold;
use crate::menu;
use crate::permit::Wish;
use reshell_files::{Fit, Keys, Order, Place, Problem, Way};
use reshell_skin::{Landing, Origin};
use reshell_sources::is_bin;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use windows::core::Result;

/// What is carried over our panels.
#[derive(Debug, PartialEq)]
pub struct Cargo {
    pub files: Vec<PathBuf>,
    /// What its owner lets us do.
    pub copy: bool,
    pub moves: bool,
}

/// News from a pad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// It is here, in physical pixels of the desktop.
    Over,
    Dropped,
}

/// What is known about dropping this cargo into this folder. Looking it up asks the disk, so it is kept while the mouse
/// stays over the same one.
pub struct Known {
    cargo: Arc<Cargo>,
    desk: usize,
    at: Place,
    fit: Option<Fit>,
}

impl App {
    /// Something is carried over a panel, or let go there.
    pub fn cargo(
        &mut self,
        window: isize,
        step: Step,
        at: (i32, i32),
        k: Keys,
        c: &Arc<Cargo>,
    ) -> Result<()> {
        let found = self.look_down(window, at, k, c);
        let way = found.as_ref().map(|f| f.2);
        let dropped = step == Step::Dropped;
        self.receive(found.as_ref().filter(|_| !dropped).map(|f| f.0.clone()));
        if let Some(v) = self.desk.views.iter().find(|v| v.is_input(window)) {
            v.pad.say(way);
        }
        if dropped {
            self.known_cargo = None;
            if let Some((_, folder, way)) = found {
                let (files, moves) = (c.files.clone(), way == Way::Move);
                let (root, order) =
                    (change_in(&folder.root, &folder.inside), Order::Bring { at: folder, files, moves });
                if self.may_change(&root) {
                    self.desk.carry_out(root, order);
                } else {
                    self.files_wait(root, order);
                }
            }
        }
        Ok(())
    }

    /// It is not over this panel any more.
    pub fn cargo_left(&mut self) {
        self.known_cargo = None;
        self.receive(None);
    }

    fn receive(&mut self, to: Option<Landing>) {
        if self.desk.session.receiving != to {
            self.desk.session.receiving = to;
            self.desk.changed = true;
        }
    }

    /// Where it would go and what would happen to it. `None`: nothing happens here.
    fn look_down(
        &mut self,
        window: isize,
        (x, y): (i32, i32),
        k: Keys,
        c: &Arc<Cargo>,
    ) -> Option<(Landing, Place, Way)> {
        let v = self.desk.views.iter().find(|v| v.is_input(window))?;
        let key = &v.hit(x, y, Instant::now())?.key;
        let to = self.desk.session.landing(self.desk.live.skin(), key)?;
        let Origin::Folder { folder, .. } = &self.desk.live.skin().feed(&to.feed)?.from else { return None };
        let at = Place { root: folder.clone(), inside: to.place.clone() };
        // Things come into the Recycle Bin with Delete.
        if is_bin(&at.root, &at.inside) {
            return None;
        }
        let same = |n: &Known| Arc::ptr_eq(&n.cargo, c) && n.desk == self.desk.number && n.at == at;
        if !self.known_cargo.as_ref().is_some_and(same) {
            // After a No the sign at the mouse says so from the start.
            let own = Wish::Change(change_in(folder, &at.inside));
            let refused = self.desk.permits.said(&own) == Ok(Some(false));
            let there = || answers_soon(&at.root, &at.inside, c.files.first().map(PathBuf::as_path));
            let fit = if refused || !there() { None } else { Fit::of(&c.files, &at) };
            self.known_cargo = Some(Known { cargo: c.clone(), desk: self.desk.number, at: at.clone(), fit });
        }
        let way = self.known_cargo.as_ref()?.fit?.way(k, c.copy, c.moves)?;
        Some((to, at, way))
    }

    /// The mouse goes down on the part with this key. Whether that is a file that can be carried away.
    pub fn take_file(&mut self, key: &str, x: i32, y: i32) -> bool {
        let can = self.desk.session.can_lift(self.desk.live.skin(), key);
        if can {
            self.desk.hold = Hold::File(key.into(), (x, y));
        }
        can
    }

    /// The person pulls this file away, with all that are chosen with it.
    pub fn lift(&mut self, key: &str) {
        self.desk.hold = Hold::Nothing;
        self.desk.session.pressed = None;
        self.hover(None);
        self.desk.changed = true;
        let skin = self.desk.live.skin();
        let Some(l) = self.desk.session.lift(skin, key) else { return };
        let Some(Origin::Folder { folder, .. }) = skin.feed(&l.feed).map(|f| &f.from) else { return };
        let (root, changes) = (folder.clone(), skin.changes(&l.feed));
        let folder = change_in(&root, &l.place);
        if !self.allowed() || is_bin(&root, &l.place) || !answers_soon(&root, &l.place, None) {
            return;
        }
        let moves = changes
            && self.desk.live.skin().change.contains(&folder)
            && match self.desk.permits.said(&Wish::Change(folder.clone())) {
                Ok(Some(a)) => a,
                // The next pull is the first that counts.
                _ => {
                    self.may_change(&folder);
                    return;
                }
            };
        let what: Vec<_> = l.files.into_iter().map(named).collect();
        match reshell_files::load(&Place { root, inside: l.place }, &what) {
            Ok(data) => self.lifting = Some(out::Load { data, moves }),
            // The panel shows by itself that it is gone.
            Err(Problem::Vanished(_)) => {}
            Err(p) => menu::tell(self.control.0, &p.to_string()),
        }
    }
}
