//! Which pictures of files are there by now. They come one by one, long after the names, so they are no part of what a source
//! says: with thousands of files, telling all of it again for each picture would take longer than reading them.
use std::collections::{HashMap, HashSet};

/// The number of a picture, and which version of it.
pub type Photo = (u64, u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Photos {
    /// The icons that are there. `None`: nobody keeps count, and all of them are.
    pub icons: Option<HashSet<u64>>,
    /// For an icon with `thumbnail = true`: the picture of what is in a file, by the number of the file.
    pub thumbs: HashMap<u64, Photo>,
    /// For the same, where there is none: the icon in large, by the number of the small one.
    pub large: HashMap<u64, Photo>,
}

impl Photos {
    /// The icon, unless it is still on its way.
    pub fn icon(&self, icon: Option<Photo>) -> Option<Photo> {
        icon.filter(|i| self.icons.as_ref().is_none_or(|all| all.contains(&i.0)))
    }
    /// What to show of this file where a thumbnail is wanted.
    pub fn best(&self, file: u64, icon: Option<Photo>) -> Option<Photo> {
        let large = || self.large.get(&icon?.0).copied();
        self.thumbs.get(&file).copied().or_else(large).or_else(|| self.icon(icon))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_picture_that_is_there_is_shown() {
        let icon = Some((5, 0));
        assert_eq!(Photos::default().icon(icon), icon, "nobody keeps count");
        let mut p = Photos { icons: Some(HashSet::new()), ..Default::default() };
        assert_eq!((p.icon(icon), p.best(1, icon)), (None, None));
        p.icons = Some(HashSet::from([5]));
        assert_eq!(p.best(1, icon), icon);
        p.large.insert(5, (6, 0));
        assert_eq!((p.best(1, icon), p.icon(icon)), (Some((6, 0)), icon));
        p.thumbs.insert(1, (7, 0));
        assert_eq!(
            (p.best(1, icon), p.best(2, icon), p.best(1, None)),
            (Some((7, 0)), Some((6, 0)), Some((7, 0)))
        );
    }
}
