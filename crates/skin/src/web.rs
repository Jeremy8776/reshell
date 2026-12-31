//! `from = "web"`: what is asked, and what is taken out of the answer. Here is only what the skin says about it. The
//! crate `sources` asks.
//!
//! Invariants:
//! - An address and a header hold only what stands in the skin and what the person filled in. A [`Filling`] has no room
//!   for anything else, so nothing that a skin sees on this computer can go out with it.
//! - The host stands in the skin, or in a whole address that the person fills in for it. The person allows exactly that
//!   one. See `Skin::put_places`.
//! - What was filled in, secrets among it, is put in at the last moment by whoever asks, and is not kept in here.
use crate::effect::Effect;
use crate::feed::Origin;
use crate::places::panel_of;
use crate::session::Session;
use crate::skin::{Skin, Source};
use crate::template::Template;
use crate::value::{Name, Val};
use reshell_address::{Url, escaped};

#[derive(Clone, Debug, PartialEq)]
pub struct Web {
    pub address: Filling,
    /// As it stands in `web` of `[permissions]`: a host, or `{ask.feed}` when the person fills in the whole address.
    pub host: String,
    pub form: Reads,
    pub headers: Vec<(String, Filling)>,
    /// Seconds.
    pub every: f32,
    /// The names of single values, and where they are in the answer.
    pub pick: Vec<(String, Path)>,
    /// Where the list is.
    pub rows: Option<Path>,
    /// The same as `pick` for each entry, from there on.
    pub row: Vec<(String, Path)>,
    /// Those of all these names that are addresses of pictures.
    pub pictures: Vec<String>,
    /// The one of an entry that is a page.
    pub link: Option<String>,
}

/// What comes back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Reads {
    #[default]
    Json,
    /// News in RSS or Atom. It always gives the same names, which are in `pick` and `row` as if the skin had written them.
    Feed,
}

/// The names from the outside in. In a list a name is a number, from 0 on. Empty: the thing itself.
pub type Path = Vec<String>;

/// Fixed text with answers of the person in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Filling(Vec<Piece>);

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Fixed(String),
    Ask(String),
}

impl Filling {
    pub(crate) fn parse(s: &str) -> Result<Filling, String> {
        let only = "only fixed text and answers of the person, such as {ask.town}, can stand here. Nothing else that a \
                    skin knows can go out";
        let one = |p: Result<&str, (&Name, bool)>| match p {
            Ok(t) => Ok(Piece::Fixed(t.into())),
            Err((Name::Ask(n), true)) => Ok(Piece::Ask(n.clone())),
            Err((Name::Ask(n), false)) => Err(format!("write {{ask.{n}}} without a : in it here")),
            Err(_) => Err(only.into()),
        };
        Template::parse(s)?.pieces().map(one).collect::<Result<_, _>>().map(Filling)
    }

    /// The names of the answers in it.
    pub fn asks(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter_map(|p| match p {
            Piece::Ask(n) => Some(n.as_str()),
            Piece::Fixed(_) => None,
        })
    }

    /// The name of the answer that is all of it.
    pub(crate) fn whole(&self) -> Option<&str> {
        match &self.0[..] {
            [Piece::Ask(n)] => Some(n),
            _ => None,
        }
    }

    /// What stands before the first answer.
    pub(crate) fn before(&self) -> &str {
        match self.0.first() {
            Some(Piece::Fixed(t)) => t,
            _ => "",
        }
    }

    fn fill(&self, answer: &dyn Fn(&str) -> Option<String>, how: fn(&str) -> String) -> Option<String> {
        let one = |p: &Piece| match p {
            Piece::Fixed(t) => Some(t.clone()),
            Piece::Ask(n) => answer(n).filter(|a| !a.is_empty()).map(|a| how(&a)),
        };
        self.0.iter().map(one).collect()
    }

    /// The whole address. `None`: an answer is missing. In an address an answer is only ever a piece of text, so it can
    /// neither lead to another host nor add a setting. Only one that is all of it is an address itself.
    pub(crate) fn address(&self, answer: &dyn Fn(&str) -> Option<String>) -> Option<Result<Url, String>> {
        let how = if self.whole().is_some() { str::to_string } else { escaped };
        self.fill(answer, how).map(|t| Url::parse(&t))
    }
}

/// An address and its headers with all answers in them, ready to be asked. It can have a secret in it, so it has no
/// `Debug`.
pub struct Request {
    pub url: Url,
    pub headers: Vec<(String, String)>,
}

impl Web {
    /// The name of the answer that is the whole address, if one is.
    pub fn whole(&self) -> Option<&str> {
        self.address.whole()
    }

    /// The names of the answers that it needs, each once.
    pub fn asks(&self) -> Vec<&str> {
        let mut all: Vec<&str> =
            self.address.asks().chain(self.headers.iter().flat_map(|h| h.1.asks())).collect();
        all.sort();
        all.dedup();
        all
    }

    /// `None`: an answer is missing. An error is one that the person can mend, by a shorter answer.
    pub fn request(&self, answer: &dyn Fn(&str) -> Option<String>) -> Option<Result<Request, String>> {
        let headers: Option<Vec<_>> =
            self.headers.iter().map(|(n, f)| Some((n.clone(), f.fill(answer, str::to_string)?))).collect();
        let (url, headers) = (self.address.address(answer)?, headers?);
        Some(url.map(|url| Request { url, headers }))
    }
}

impl Session {
    /// `"visit item"`. Only what a source gave is ever opened, never what a script made up.
    pub(crate) fn visit(&mut self, skin: &Skin, key: &str) {
        let field = |feed: &str| match &skin.feed(feed)?.from {
            Origin::Web(w) => w.link.as_deref(),
            _ => None,
        };
        let found = match self.entry_at(skin, key) {
            Some((Source::Data(feed), i)) => field(feed).and_then(|f| {
                let a = self.fed_of(panel_of(key)).get(feed)?;
                a.list.get(i)?.get(f)
            }),
            Some(_) => None,
            None => self.about.get(panel_of(key)).and_then(|a| a.entry.get(field(&a.feed)?)),
        };
        let Some(Val::Text(t)) = found else { return };
        // The home network is for sources that the person allowed, not for whoever wrote the answer.
        if let Some(u) = Url::parse(t).ok().filter(|u| u.https && !u.host.home()) {
            self.effects.push(Effect::Visit(u.whole()));
        }
    }
}
