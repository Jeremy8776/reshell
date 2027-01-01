//! The visuals of one holder, from back to front. Only those that change their place among the others are taken out and put
//! back, because the compositor does a lot of work for each of them, and a list that scrolls has many.
//!
//! Invariant: `shown` is what lies in the holder. When something went wrong on the way it is empty, and the next time all of
//! them are laid anew.
use windows::UI::Composition::*;
use windows::core::*;

#[derive(Default)]
pub struct Pile {
    shown: Vec<ContainerVisual>,
}

impl Pile {
    /// Lay these in the holder, and nothing else.
    pub fn lay<'a>(
        &mut self,
        root: &ContainerVisual,
        want: impl Iterator<Item = &'a ContainerVisual> + Clone,
    ) -> Result<()> {
        if self.shown.iter().eq(want.clone()) {
            return Ok(());
        }
        let all = root.Children()?;
        let was = std::mem::take(&mut self.shown);
        if was.is_empty() {
            all.RemoveAll()?;
        }
        let want: Vec<ContainerVisual> = want.cloned().collect();
        for gone in was.iter().filter(|v| !want.contains(v)) {
            all.Remove(gone)?;
        }
        let places: Vec<Option<usize>> = want.iter().map(|v| was.iter().position(|w| w == v)).collect();
        let stay = staying(&places);
        for (i, v) in want.iter().enumerate().filter(|(i, _)| !stay[*i]) {
            if places[i].is_some() {
                all.Remove(v)?;
            }
            match i.checked_sub(1) {
                Some(below) => all.InsertAbove(v, &want[below])?,
                None => all.InsertAtBottom(v)?,
            }
        }
        self.shown = want;
        Ok(())
    }

    pub fn remove(&mut self, root: &ContainerVisual, gone: &ContainerVisual) -> Result<()> {
        self.shown.retain(|v| v != gone);
        root.Children()?.Remove(gone)
    }
}

/// Which of them can stay where they are, as many as possible: the longest run of places that only goes up. `places` is where
/// each was before, or nothing for a new one.
fn staying(places: &[Option<usize>]) -> Vec<bool> {
    // The last one of the best run of each length, and which one comes before each.
    let (mut ends, mut before): (Vec<usize>, Vec<Option<usize>>) = (vec![], vec![None; places.len()]);
    for (i, place) in places.iter().enumerate().filter(|p| p.1.is_some()) {
        let long = ends.partition_point(|e| places[*e] < *place);
        before[i] = long.checked_sub(1).map(|l| ends[l]);
        if long == ends.len() { ends.push(i) } else { ends[long] = i }
    }
    let mut stay = vec![false; places.len()];
    for i in std::iter::successors(ends.last().copied(), |i| before[*i]) {
        stay[i] = true;
    }
    stay
}

#[cfg(test)]
mod tests {
    use super::super::Ctx;
    use super::*;

    #[test]
    fn only_those_that_change_places_are_moved() {
        let stay = |p: &[i32]| {
            let all: Vec<_> = p.iter().map(|i| usize::try_from(*i).ok()).collect();
            staying(&all).iter().map(|s| if *s { 'x' } else { '.' }).collect::<String>()
        };
        assert_eq!(stay(&[]), "");
        assert_eq!(stay(&[0, 1, 2]), "xxx");
        assert_eq!(stay(&[-1, -1]), "..");
        // Scrolled down by one and up by two: the rows that go round are the only ones.
        assert_eq!(stay(&[1, 2, 3, 0]), "xxx.");
        assert_eq!(stay(&[3, 4, 0, 1, 2]), "..xxx");
        assert_eq!(stay(&[0, -1, 2, -1, 3]), "x.x.x");
        assert_eq!(stay(&[2, 1, 0]).matches('x').count(), 1);
    }

    #[test]
    fn the_holder_has_what_was_wanted_in_that_order() {
        super::super::trial::with(order);
    }

    fn order(c: &Ctx) {
        let one = || c.gfx.compositor.CreateContainerVisual().unwrap();
        let (root, v) = (one(), [one(), one(), one(), one(), one()]);
        let mut pile = Pile::default();
        for want in [&[0, 1, 2][..], &[1, 2, 0], &[3, 2, 4, 0], &[0, 1, 2, 3, 4], &[4, 3, 2, 1, 0], &[], &[2]]
        {
            pile.lay(&root, want.iter().map(|i| &v[*i])).unwrap();
            let there: Vec<ContainerVisual> =
                root.Children().unwrap().into_iter().map(|c| c.cast().unwrap()).collect();
            assert!(there.iter().eq(want.iter().map(|i| &v[*i])), "{want:?}");
        }
        pile.remove(&root, &v[2]).unwrap();
        assert_eq!(root.Children().unwrap().Count().unwrap(), 0);
    }
}
