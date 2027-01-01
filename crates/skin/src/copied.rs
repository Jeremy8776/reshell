//! What a skin may see of the things that the person has copied: the texts, and only with a word of its own for each the pictures
//! and the texts that are pinned. Reshell asks for all of it in one question, see `Wish::Clips`.
use crate::feed::{Feed, Origin};
use crate::reader::Section;
use crate::skin::Skin;

/// What it gets beside the texts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Copied {
    pub pictures: bool,
    /// Texts can be pinned, and are there again after a restart. Reshell keeps those itself.
    pub pins: bool,
}

/// `clipboard`, `clipboard_pictures` and `clipboard_pins` under `[permissions]`.
pub fn permissions(asks: &Section) -> Option<Copied> {
    let clipboard = asks.flag("clipboard").unwrap_or(false);
    let flag = |name: &'static str| {
        let on = asks.flag(name).unwrap_or(false);
        if on && !clipboard {
            asks.rd.report(asks.at, format!("{name} = true needs clipboard = true beside it"));
        }
        on
    };
    let copied = Copied { pictures: flag("clipboard_pictures"), pins: flag("clipboard_pins") };
    clipboard.then_some(copied)
}

/// The sources are read before the permissions.
pub fn fill(feeds: &mut [Feed], may: Option<Copied>) {
    for f in feeds {
        if let Origin::Clips(c) = &mut f.from {
            *c = may.unwrap_or_default();
        }
    }
}

impl Skin {
    /// Whether this is a source of what was copied.
    pub(crate) fn has_clips(&self, feed: &str) -> bool {
        self.feed(feed).is_some_and(|f| matches!(f.from, Origin::Clips(_)))
    }
}
