//! What tiling remembers about windows, and which one belongs where. No calls of Windows, so all of it has tests.
use super::mover::{Home, same};
use std::collections::{HashMap, HashSet};
use windows::Win32::Foundation::RECT;

/// An open window, as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub id: isize,
    pub screen: isize,
    /// Minimised. Its screen says nothing then.
    pub down: bool,
    /// Neither minimised, maximised nor full screen.
    pub normal: bool,
    /// It keeps its size, or it is always on top. A layout leaves it alone.
    pub floats: bool,
    /// Larger for one that was used later.
    pub used: u64,
}

/// A window that stands where we have put it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub home: Home,
    /// The lasting name of the screen.
    pub screen: u64,
    /// The zone it was dropped into. `None`: a layout has placed it.
    pub zone: Option<String>,
    /// The place it was given. `None`: it has to be put there again.
    pub to: Option<RECT>,
    /// Where it came to rest. Some programs do not take every size.
    pub rests: Option<RECT>,
    pub tries: u8,
}

impl Held {
    /// The person or its program has moved it since.
    pub fn wandered(&self, now: RECT) -> bool {
        self.rests.is_some_and(|r| !same(r, now))
    }
}

/// A window that still has the size that we gave it, and nobody would want that back.
struct Left {
    home: Home,
    size: (i32, i32),
}

#[derive(Default)]
pub struct Book {
    pub held: HashMap<isize, Held>,
    /// All windows, in the order in which layouts place them.
    order: Vec<isize>,
    /// Those that the person has taken out of the layouts.
    pub free: HashSet<isize>,
    /// Those that the person has carried away from a place of ours, with where they were before that.
    left: HashMap<isize, Left>,
    /// Those that Windows does not let us move.
    pub stays: HashSet<isize>,
}

impl Book {
    /// New windows go to the end. `exists`: a window may only be on another virtual desktop.
    pub fn meet(&mut self, all: &[Open], exists: impl Fn(isize) -> bool) {
        let there = |id: &isize| all.iter().any(|w| w.id == *id) || exists(*id);
        self.order.retain(there);
        self.held.retain(|id, _| there(id));
        self.free.retain(there);
        self.stays.retain(there);
        self.left.retain(|id, _| there(id));
        for w in all {
            if !self.order.contains(&w.id) {
                self.order.push(w.id);
            }
        }
    }

    /// The person has carried it away, and it stands at `now`.
    pub fn leave(&mut self, id: isize, now: RECT) {
        if let Some(h) = self.held.remove(&id) {
            self.left.insert(id, Left { home: h.home, size: size(now) });
        }
    }

    /// It gets a place again and stands at `now`: where it was before we first moved it. Once the person has given it another
    /// size, it is all theirs, and that counts.
    pub fn home(&mut self, id: isize, now: RECT) -> Option<Home> {
        self.left.remove(&id).filter(|l| l.size == size(now)).map(|l| l.home)
    }

    /// Nobody arranges any window now, so all are where they belong.
    pub fn settle(&mut self) {
        self.left.clear();
    }

    /// The windows that a layout on this screen has to place, in their order.
    pub fn members(&self, all: &[Open], screen: isize) -> Vec<isize> {
        let fits = |id: &isize| {
            let w = all.iter().find(|w| w.id == *id);
            w.is_some_and(|w| w.normal && !w.floats && w.screen == screen)
                && !self.free.contains(id)
                && !self.stays.contains(id)
        };
        self.order.iter().copied().filter(fits).collect()
    }

    /// The window was dropped on the place with this number of a layout, whose windows are `members` and whose places are
    /// `places`. On the same screen it changes places with the one that is there, else the others make room.
    pub fn drop_on(&mut self, id: isize, place: usize, places: usize, members: &[isize], all: &[Open]) {
        self.free.remove(&id);
        let used = |id: &isize| all.iter().find(|w| w.id == *id).map(|w| w.used);
        // Several can lie in the last place. The one on top was used last.
        let its = members
            .iter()
            .enumerate()
            .filter(|(i, m)| (*i).min(places.saturating_sub(1)) == place && **m != id);
        let there = its.map(|m| *m.1).max_by_key(used);
        let at = |order: &[isize], id: isize| order.iter().position(|o| *o == id);
        match there {
            Some(other) if members.contains(&id) => {
                if let (Some(a), Some(b)) = (at(&self.order, id), at(&self.order, other)) {
                    self.order.swap(a, b);
                }
            }
            Some(other) => {
                self.order.retain(|o| *o != id);
                let to = at(&self.order, other).unwrap_or(self.order.len());
                self.order.insert(to, id);
            }
            // Its own place, or an empty screen.
            None => {}
        }
    }
}

fn size(r: RECT) -> (i32, i32) {
    (r.right - r.left, r.bottom - r.top)
}

/// Whether a window that is dragged is being moved. Otherwise an edge or a corner of it is pulled, or nothing has happened yet.
pub fn moving(before: RECT, now: RECT) -> bool {
    if size(before) == size(now) {
        return before != now;
    }
    // Moving a maximised window gives it back its own size, so the size alone does not tell. Whoever pulls an edge leaves
    // the opposite corner where it is.
    let across = before.left == now.left || before.right == now.right;
    let down = before.top == now.top || before.bottom == now.bottom;
    !(across && down)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: isize, screen: isize) -> Open {
        Open { id, screen, down: false, normal: true, floats: false, used: id as u64 }
    }
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }
    fn book(all: &[Open]) -> Book {
        let mut b = Book::default();
        b.meet(all, |_| false);
        b
    }

    #[test]
    fn windows_keep_their_order_and_new_ones_go_to_the_end() {
        let mut b = book(&[w(5, 1), w(3, 1)]);
        let all = [w(3, 1), w(9, 1), w(5, 1)];
        b.meet(&all, |_| false);
        assert_eq!(b.members(&all, 1), [5, 3, 9]);
        // Minimised for a while: the others close up, and it comes back to its place.
        let without = [w(3, 1), w(9, 1), Open { normal: false, ..w(5, 1) }];
        b.meet(&without, |_| false);
        assert_eq!((b.members(&without, 1), b.members(&all, 1)), (vec![3, 9], vec![5, 3, 9]));
        // On another virtual desktop it is still there. Closed, it is forgotten.
        b.meet(&all[..2], |id| id == 5);
        assert_eq!(b.members(&all, 1), [5, 3, 9]);
        b.meet(&all[..2], |_| false);
        b.meet(&all, |_| false);
        assert_eq!(b.members(&all, 1), [3, 9, 5]);
    }

    #[test]
    fn some_windows_are_left_alone() {
        let all = [w(1, 1), w(2, 1), w(3, 2), w(4, 1), Open { floats: true, ..w(5, 1) }];
        let mut b = book(&all);
        b.free.insert(1);
        b.stays.insert(2);
        assert_eq!((b.members(&all, 1), b.members(&all, 2)), (vec![4], vec![3]));
        b.meet(&all[2..], |_| false);
        assert!(b.free.is_empty() && b.stays.is_empty());
    }

    #[test]
    fn dropping_a_window_on_another_changes_their_places() {
        let all = [w(1, 1), w(2, 1), w(3, 1), w(4, 1)];
        let mut b = book(&all);
        let m = b.members(&all, 1);
        b.drop_on(1, 1, 3, &m, &all);
        assert_eq!(b.members(&all, 1), [2, 1, 3, 4]);
        // Two lie in the last place. The one that was used last is the one that the person sees.
        b.drop_on(2, 2, 3, &b.members(&all, 1), &all);
        assert_eq!(b.members(&all, 1), [4, 1, 3, 2]);
        // On its own place nothing happens.
        b.drop_on(1, 1, 3, &b.members(&all, 1), &all);
        assert_eq!(b.members(&all, 1), [4, 1, 3, 2]);
    }

    #[test]
    fn a_window_from_another_screen_pushes_the_others_on() {
        let all = [w(1, 1), w(2, 1), w(3, 2)];
        let mut b = book(&all);
        b.free.insert(3);
        b.drop_on(3, 0, 3, &[1, 2], &all);
        let now = [w(1, 1), w(2, 1), w(3, 1)];
        assert_eq!(b.members(&now, 1), [3, 1, 2]);
    }

    #[test]
    fn moving_is_told_from_pulling_an_edge() {
        let was = r(500, 300, 1100, 700);
        assert!(!moving(was, was));
        assert!(moving(was, r(510, 300, 1110, 700)) && moving(was, r(0, 0, 600, 400)));
        // Edges and corners.
        for pulled in
            [r(500, 300, 1200, 700), r(400, 300, 1100, 700), r(400, 200, 1100, 700), r(500, 300, 900, 900)]
        {
            assert!(!moving(was, pulled), "{pulled:?}");
        }
        // A maximised window gets its own size as it is taken away from the edge.
        assert!(moving(r(0, 0, 2560, 1392), r(700, 40, 1300, 440)));
    }

    #[test]
    fn a_window_that_was_carried_away_still_knows_where_it_was_first() {
        let home = |x| Home::at(r(x, 0, x + 300, 200));
        let held = |x| Held { home: home(x), ..Default::default() };
        let mut b = book(&[w(1, 1), w(2, 1)]);
        b.held = HashMap::from([(1, held(50)), (2, held(70))]);
        b.leave(1, r(10, 10, 510, 410));
        b.leave(2, r(10, 10, 510, 410));
        assert!(b.held.is_empty());
        // Moved again, but its size is still ours.
        assert_eq!(b.home(1, r(90, 90, 590, 490)), Some(home(50)));
        assert_eq!(b.home(1, r(90, 90, 590, 490)), None, "once");
        // The person has made it as large as they want it.
        assert_eq!(b.home(2, r(10, 10, 400, 410)), None);
        b.held = HashMap::from([(1, held(50))]);
        b.leave(1, r(0, 0, 9, 9));
        b.settle();
        assert_eq!(b.home(1, r(0, 0, 9, 9)), None);
    }

    #[test]
    fn a_window_that_was_moved_since_is_not_put_back() {
        let h = Held { rests: Some(r(0, 0, 100, 100)), ..Default::default() };
        assert!(!h.wandered(r(0, 1, 100, 100)) && h.wandered(r(50, 0, 150, 100)));
        assert!(!Held::default().wandered(r(50, 0, 150, 100)), "it is still on its way");
    }
}
