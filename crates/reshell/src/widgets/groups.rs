//! Widgets that the person has put together. They are kept with the places and with the same mark as bars that are joined,
//! see `bonds.rs`: a number that all of them have. A bar and a widget are never in one group, because only widgets can be
//! chosen and only bars touch at an edge.
//!
//! Invariants:
//! - Nobody is in a group alone.
//! - One whose skin is off stays in its group, and its place goes along with the others.
use crate::bonds::Bar;
use crate::kept::{At, Places};
use std::path::PathBuf;

impl Places {
    /// This one and all that it is in a group with.
    pub fn group_of(&self, one: &Bar) -> Vec<Bar> {
        self.joined_to(one)
    }

    /// All of these are one group from now on, with everything that each of them was in a group with. The places of all of
    /// them have to be known.
    pub fn group(&mut self, all: &[Bar]) {
        let mut out: Vec<Bar> = vec![];
        for b in all.iter().flat_map(|b| self.joined_to(b)) {
            if !out.contains(&b) {
                out.push(b);
            }
        }
        self.bind(&out);
    }

    /// Whether these are exactly one group already.
    pub fn is_group(&self, all: &[Bar]) -> bool {
        let Some(first) = all.first().filter(|_| all.len() > 1) else { return false };
        let its = self.joined_to(first);
        its.len() == all.len() && all.iter().all(|b| its.contains(b))
    }

    /// Each of them stands for itself again.
    pub fn take_apart(&mut self, one: &Bar) {
        self.joined_to(one).iter().for_each(|b| self.bind(std::slice::from_ref(b)));
    }

    /// Those of a group that are not on the screen now, because their skins are off, go along by this much and to this
    /// screen.
    pub fn carry_along(&mut self, hidden: &[Bar], screen: u64, by: (f32, f32)) {
        for (_, b) in hidden.iter().enumerate().filter(|(i, b)| !hidden[..*i].contains(b)) {
            if let Some(k) = self.one(b)
                && let At::Free(x, y) | At::Laid(x, y) = k.at
            {
                (k.screen, k.at) = (screen, At::Laid(x + by.0, y + by.1));
            }
        }
    }

    /// Nobody is in a group alone, for example after a skin was put back or a file was deleted.
    pub fn tidy_groups(&mut self) {
        let groups: Vec<u32> = self.0.iter().filter_map(|k| k.tie.bond).map(|b| b.0).collect();
        for k in &mut self.0 {
            k.tie.bond.take_if(|b| groups.iter().filter(|g| **g == b.0).count() < 2);
            k.tie.middle = k.tie.middle.filter(|_| k.tie.bond.is_some());
        }
    }

    /// Places with groups of their own are about to come in for these skins. The groups of all others get other numbers
    /// where theirs are in use there, or two groups would become one.
    pub fn keep_groups_apart(&mut self, skins: &[PathBuf], coming: &Places) {
        let used: Vec<u32> = coming.only(skins).0.iter().filter_map(|k| k.tie.bond).map(|b| b.0).collect();
        let all = self.0.iter().filter_map(|k| k.tie.bond).map(|b| b.0);
        let next = all.chain(used.iter().copied()).max().unwrap_or(0) + 1;
        for k in &mut self.0 {
            if let Some(b) = k.tie.bond.as_mut().filter(|b| used.contains(&b.0)) {
                b.0 += next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::Tie;
    use std::path::Path;

    fn who(n: &str) -> Bar {
        Bar::new(Path::new(n), "box")
    }
    fn place(p: &Places, n: &str) -> (u64, At) {
        let k = p.0.iter().find(|k| who(n).is(Path::new(&k.skin), &k.panel)).unwrap();
        (k.screen, k.at)
    }
    fn places(names: &[&str]) -> Places {
        let mut p = Places::default();
        names.iter().enumerate().for_each(|(i, n)| {
            p.keep(Path::new(n), "box", 7, At::Free(100.0 * i as f32, 0.0));
        });
        p
    }

    #[test]
    fn a_group_takes_in_the_groups_of_all_that_are_chosen() {
        let mut p = places(&["a", "b", "c", "d", "e"]);
        p.group(&[who("a"), who("b")]);
        p.group(&[who("c"), who("d")]);
        assert!(p.is_group(&[who("b"), who("a")]) && !p.is_group(&[who("b"), who("c")]));
        p.group(&[who("b"), who("d")]);
        assert_eq!(p.group_of(&who("c")), ["a", "b", "c", "d"].map(who));
        assert_eq!(p.group_of(&who("e")), [who("e")]);
        p.take_apart(&who("a"));
        assert!(p.0.iter().all(|k| k.tie == Tie::default()));
    }

    #[test]
    fn a_group_is_there_again_after_a_restart() {
        let folder = std::env::temp_dir().join(format!("reshell-groups-{}", std::process::id()));
        let mut p = places(&["a", "b", "c"]);
        p.group(&[who("a"), who("c")]);
        p.keep(Path::new("c"), "box", 7, At::Laid(208.0, 0.5));
        p.lies_over(&who("c"), true);
        p.write(&folder).unwrap();
        let back = Places::read(&folder);
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.group_of(&who("c")), [who("a"), who("c")]);
        assert_eq!(place(&back, "c"), (7, At::Laid(208.0, 0.5)));
    }

    #[test]
    fn nobody_is_in_a_group_alone() {
        let mut p = places(&["a", "b", "c", "d"]);
        p.group(&[who("a"), who("b")]);
        p.group(&[who("c"), who("d")]);
        p.forget(Path::new("b"), None);
        p.tidy_groups();
        assert_eq!(p.tie(Path::new("a"), "box").bond, None);
        assert!(p.is_group(&[who("c"), who("d")]));
    }

    #[test]
    fn one_whose_skin_is_off_goes_along() {
        let mut p = places(&["a", "b", "c"]);
        p.group(&[who("a"), who("b")]);
        // Named twice, because two of its group are in the hand. It goes once.
        p.carry_along(&[who("b"), who("b")], 9, (10.0, -5.0));
        assert_eq!(place(&p, "b"), (9, At::Laid(110.0, -5.0)));
        assert_eq!(place(&p, "a"), (7, At::Free(0.0, 0.0)));
    }

    #[test]
    fn the_groups_of_a_layout_do_not_mix_with_others() {
        let mut p = places(&["a", "b", "x", "y"]);
        p.group(&[who("x"), who("y")]);
        let mut layout = places(&["a", "b"]);
        layout.group(&[who("a"), who("b")]);
        let its: Vec<PathBuf> = ["a", "b"].map(PathBuf::from).to_vec();
        p.take(&its, &layout);
        assert!(p.is_group(&[who("a"), who("b")]) && p.is_group(&[who("x"), who("y")]));
        // The layout itself comes in as it is, or it would not be the chosen one any more.
        assert!(p.only(&its).same(&layout));
    }
}
