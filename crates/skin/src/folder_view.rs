//! How a folder is shown: its order, what is left out, what stands together, and whether what is in the folders inside it is
//! looked for as well. Each of these stands in the skin, or in a value of the skin that the person changes.
//!
//! What the words mean is the matter of the crate `sources`, which reads the folder. Here they are only passed on.
use crate::feed::Origin;
use crate::session::Session;
use crate::value::Val;

/// Letters that it looks at.
const LONGEST_SOUGHT: usize = 100;
/// Words in one filter.
const MOST_WORDS: usize = 40;
/// Letters that a search in the folders inside needs. One alone would find half of all files.
pub(crate) const LEAST_SOUGHT: usize = 2;

/// What a skin can leave files out by. Those of one kind mean either, and those of different kinds mean both.
pub const FILTERS: [&str; 22] = [
    "folders",
    "documents",
    "pictures",
    "films",
    "music",
    "archives",
    "programs",
    "shortcuts",
    "others",
    "today",
    "yesterday",
    "week",
    "month",
    "year",
    "older",
    "empty",
    "tiny",
    "small",
    "medium",
    "large",
    "huge",
    "gigantic",
];

/// Yes or no, or what this value of the skin in `my.` says.
#[derive(Clone, Debug, PartialEq)]
pub enum Whether {
    Is(bool),
    Own(String),
}

/// Who says the order of the files in a folder, or what stands together there.
#[derive(Clone, Debug, PartialEq)]
pub enum SortBy {
    Is(FileSort),
    /// This text of the skin, in `my.`: one of the names in [`FileSort::ALL`], or with a `-` before it for the other way
    /// round.
    Own(String),
}

/// Some of [`FILTERS`].
#[derive(Clone, Debug, PartialEq)]
pub enum Words {
    Are(Vec<String>),
    /// This text of the skin, in `my.`, has them with spaces between.
    Own(String),
}

/// What is written about it in the skin.
#[derive(Clone, Debug, PartialEq)]
pub struct Manner {
    pub sort: SortBy,
    /// Also those that Windows hides.
    pub hidden: Whether,
    /// The text of the skin, in `my.`, with the letters that names have to fit.
    pub find: Option<String>,
    /// Also in all folders inside, while there are letters.
    pub deep: Whether,
    pub filter: Words,
    pub group: Option<SortBy>,
    /// Some list shows it as a tree. See `branches.rs`.
    pub tree: bool,
}

impl Default for Manner {
    fn default() -> Manner {
        Manner {
            sort: SortBy::Is(FileSort::Name),
            hidden: Whether::Is(false),
            find: None,
            deep: Whether::Is(false),
            filter: Words::Are(vec![]),
            group: None,
            tree: false,
        }
    }
}

impl Manner {
    /// The values of the skin that it goes by.
    pub(crate) fn own(&self) -> impl Iterator<Item = &String> {
        let sorts = [Some(&self.sort), self.group.as_ref()].into_iter().flatten();
        let sorts = sorts.filter_map(|s| if let SortBy::Own(n) = s { Some(n) } else { None });
        let flags = [&self.hidden, &self.deep];
        let flags = flags.into_iter().filter_map(|w| if let Whether::Own(n) = w { Some(n) } else { None });
        let words = if let Words::Own(n) = &self.filter { Some(n) } else { None };
        sorts.chain(flags).chain(&self.find).chain(words)
    }
}

/// The order of the files in a folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileSort {
    #[default]
    Name,
    /// The newest first.
    Changed,
    /// The largest first.
    Size,
    Kind,
}

impl FileSort {
    pub const ALL: [(&str, FileSort); 4] = [
        ("name", FileSort::Name),
        ("changed", FileSort::Changed),
        ("size", FileSort::Size),
        ("kind", FileSort::Kind),
    ];
    /// `true`: the other way round. `None`: this is no order.
    fn named(text: &str) -> Option<(FileSort, bool)> {
        let (name, turned) = text.strip_prefix('-').map_or((text, false), |n| (n, true));
        FileSort::ALL.iter().find(|s| s.0 == name).map(|s| (s.1, turned))
    }
    /// What is no order is the one by name.
    pub fn parse(text: &str) -> (FileSort, bool) {
        FileSort::named(text).unwrap_or_default()
    }
}

/// The same as it is at this moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FolderView {
    /// `true`: the other way round.
    pub sort: (FileSort, bool),
    pub hidden: bool,
    /// Without spaces around it.
    pub find: String,
    /// Never without letters.
    pub deep: bool,
    pub filter: Vec<String>,
    pub group: Option<(FileSort, bool)>,
    /// Many folders of it can be on the screen at the same time.
    pub tree: bool,
}

/// The letters that somebody has typed to find something, as sources and lists look for them.
pub(crate) fn letters(typed: &str) -> String {
    typed.trim().chars().take(LONGEST_SOUGHT).collect()
}

impl Session {
    fn text(&self, name: &str) -> String {
        self.my.get(name).map(Val::show).unwrap_or_default()
    }

    /// How the folder of this source is shown now.
    pub fn view_of(&self, from: &Origin) -> FolderView {
        let Origin::Folder { manner: s, .. } = from else { return FolderView::default() };
        let is = |w: &Whether| match w {
            Whether::Is(b) => *b,
            Whether::Own(n) => self.my.get(n).is_some_and(Val::holds),
        };
        let find = s.find.as_ref().map(|n| letters(&self.text(n))).unwrap_or_default();
        FolderView {
            sort: match &s.sort {
                SortBy::Is(s) => (*s, false),
                SortBy::Own(n) => FileSort::parse(&self.text(n)),
            },
            hidden: is(&s.hidden),
            deep: is(&s.deep) && find.chars().count() >= LEAST_SOUGHT,
            find,
            tree: s.tree,
            filter: match &s.filter {
                Words::Are(all) => all.clone(),
                Words::Own(n) => {
                    // In one order, so that the same words are the same question.
                    let text = self.text(n);
                    let has = |f: &&&str| text.split_whitespace().take(MOST_WORDS).any(|w| w == **f);
                    FILTERS.iter().filter(has).map(|f| f.to_string()).collect()
                }
            },
            group: match &s.group {
                None => None,
                Some(SortBy::Is(s)) => Some((*s, false)),
                Some(SortBy::Own(n)) => FileSort::named(&self.text(n)),
            },
        }
    }
}
