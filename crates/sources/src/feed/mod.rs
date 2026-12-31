//! News as sites offer it: RSS from 0.9 to 2.0, Atom and RDF. All of them become the same few things, so a skin needs no
//! idea of how a site writes them.
//!
//! Invariants:
//! - What comes out has fixed names and is plain text of a bounded length. No tag, no picture and no address in a text
//!   ever gets through.
//! - `link` is a page on the internet with https, or nothing. `picture` is an address. Whether it may be asked for is up to whoever asks.
//! - Whatever comes, reading it ends soon and gives a feed or a sentence that says what is wrong. See `xml`.
mod dates;
mod letters;
mod signs;
mod xml;

use crate::json::{Fact, Facts, Found, MOST};
use reshell_address::Url;
use signs::{line, words};
use std::collections::BTreeSet;
use xml::Element;

/// Letters of a title and of a text.
const LONGEST_TITLE: usize = 300;
const LONGEST_TEXT: usize = 1000;
/// Letters of `id`.
const LONGEST_ID: usize = 200;

/// Sets of names. Their addresses are only names here: nobody visits them.
#[derive(Clone, Copy, PartialEq)]
enum Space {
    /// Without any, as in RSS 2.0, or one of those that RSS had before.
    Rss,
    Atom,
    Dublin,
    Content,
    Media,
    Itunes,
    Rdf,
    Other,
}

fn space(e: &Element) -> Space {
    let s = e.space.trim_end_matches(['/', '#']).to_ascii_lowercase();
    match s.strip_prefix("https://").or(s.strip_prefix("http://")).unwrap_or(&s) {
        ""
        | "purl.org/rss/1.0"
        | "my.netscape.com/rdf/simple/0.9"
        | "channel.netscape.com/rdf/simple/0.9"
        | "backend.userland.com/rss2"
        | "blogs.law.harvard.edu/tech/rss"
        | "purl.org/rss/2.0" => Space::Rss,
        "atom" | "www.w3.org/2005/atom" | "purl.org/atom/ns" => Space::Atom,
        "dc" | "dcterms" | "purl.org/dc/elements/1.1" | "purl.org/dc/terms" => Space::Dublin,
        "content" | "purl.org/rss/1.0/modules/content" => Space::Content,
        "media" | "search.yahoo.com/mrss" => Space::Media,
        "itunes" | "www.itunes.com/dtds/podcast-1.0.dtd" => Space::Itunes,
        "rdf" | "www.w3.org/1999/02/22-rdf-syntax-ns" => Space::Rdf,
        _ => Space::Other,
    }
}

fn is(e: &Element, of: Space, name: &str) -> bool {
    e.name == name && space(e) == of
}

fn first<'a>(e: &'a Element, of: Space, name: &str) -> Option<&'a Element> {
    e.elements().find(|e| is(e, of, name))
}

/// The feed in an answer from this address.
pub fn take(from: &Url, answer: &[u8]) -> Result<Found, String> {
    let whole = xml::read(letters::read(answer)?.trim_start_matches('\u{feff}'))?;
    let (head, entries): (&Element, Vec<&Element>) = if is(&whole, Space::Atom, "feed") {
        (&whole, whole.elements().filter(|e| is(e, Space::Atom, "entry")).collect())
    } else if whole.name == "rss" || is(&whole, Space::Rdf, "RDF") {
        let channel = first(&whole, Space::Rss, "channel").ok_or("The feed is empty")?;
        // RSS 2.0 has them inside, the others beside it.
        let all = channel.elements().chain(whole.elements());
        (channel, all.filter(|e| is(e, Space::Rss, "item")).collect())
    } else if whole.name.eq_ignore_ascii_case("html") {
        return Err("The address leads to a page and not to its feed".into());
    } else {
        return Err("The answer is not a feed of RSS or Atom".into());
    };
    let mut ids = BTreeSet::new();
    let list = entries.into_iter().take(MOST).map(|e| entry(from, e, &mut ids)).collect();
    Ok(Found { values: vec![("title".into(), text(title(head, LONGEST_TITLE)))], list })
}

fn text(t: String) -> Fact {
    if t.is_empty() { Fact::Nothing } else { Fact::Text(t) }
}

fn title(e: &Element, most: usize) -> String {
    let of =
        first(e, Space::Atom, "title").or(first(e, Space::Rss, "title")).or(first(e, Space::Dublin, "title"));
    of.map_or(String::new(), |t| shown(t, most))
}

/// What people read of an element.
fn shown(e: &Element, most: usize) -> String {
    match (space(e), e.get("type").unwrap_or("text")) {
        // Atom says when a text is no HTML, and then a < in it is a <.
        (Space::Atom, "text" | "text/plain" | "xhtml" | "application/xhtml+xml") => line(&e.text(), most),
        (Space::Media, "plain") => line(&e.text(), most),
        _ => words(&e.text(), most),
    }
}

fn entry(from: &Url, e: &Element, ids: &mut BTreeSet<String>) -> Facts {
    let mut name = title(e, LONGEST_TITLE);
    let body = [
        (Space::Rss, "description"),
        (Space::Atom, "summary"),
        (Space::Media, "description"),
        (Space::Content, "encoded"),
        (Space::Atom, "content"),
        (Space::Dublin, "description"),
        (Space::Itunes, "summary"),
    ];
    let mut body = body.iter().filter_map(|(of, n)| first(e, *of, n)).map(|e| shown(e, LONGEST_TEXT));
    let mut body = body.find(|t| !t.is_empty()).unwrap_or_default();
    // RSS lets an entry do without a title. A list of nothing helps nobody.
    if name.is_empty() {
        name = line(&body, LONGEST_TITLE);
    }
    if body == name {
        body = String::new();
    }
    let times = [
        (Space::Rss, "pubDate"),
        (Space::Atom, "published"),
        (Space::Atom, "updated"),
        (Space::Dublin, "date"),
        (Space::Atom, "issued"),
        (Space::Atom, "modified"),
        (Space::Dublin, "issued"),
        (Space::Dublin, "created"),
    ];
    let when = times.iter().filter_map(|(of, n)| dates::read(&first(e, *of, n)?.text())).next();
    let link = link(e).and_then(|l| from.join(l.trim()).ok()).filter(|u| u.https && !u.host.home());
    let link = link.map_or(String::new(), |u| u.whole());
    let picture = picture(e).and_then(|p| from.join(p.trim()).ok()).map_or(String::new(), |u| u.whole());

    let given = first(e, Space::Rss, "guid").or(first(e, Space::Atom, "id"));
    let given = given.map(|g| line(&g.text(), LONGEST_ID)).filter(|g| !g.is_empty());
    let base = given.unwrap_or_else(|| line(if link.is_empty() { &name } else { &link }, LONGEST_ID));
    let mut id = base.clone();
    // Two that say the same still are two. There are never more tries than entries.
    let mut n = 1;
    while !ids.insert(id.clone()) {
        n += 1;
        id = format!("{base} {n}");
    }
    let all = [
        ("id", id),
        ("title", name),
        ("text", body),
        ("when", when.unwrap_or_default()),
        ("link", link),
        ("picture", picture),
    ];
    all.map(|(n, t)| (n.to_string(), text(t))).into()
}

fn link(e: &Element) -> Option<String> {
    let links = || e.elements().filter(|e| is(e, Space::Atom, "link"));
    let page = links().find(|l| l.get("rel").is_none_or(|r| r == "alternate")).and_then(|l| l.get("href"));
    let plain = || first(e, Space::Rss, "link").map(Element::text).filter(|t| !t.trim().is_empty());
    // It is an address unless it says that it is none.
    let named = || {
        let g = first(e, Space::Rss, "guid").filter(|g| g.get("isPermaLink") != Some("false"))?;
        Some(g.text()).filter(|t| t.trim().starts_with("https://"))
    };
    plain().or_else(|| page.map(String::from)).or_else(named)
}

/// The address of the first picture that the entry names as one.
fn picture(e: &Element) -> Option<String> {
    let kind = |e: &Element| e.get("type").is_some_and(|t| t.starts_with("image/"));
    let media = |e: &Element| -> Option<String> {
        let own = e.elements().find(|e| is(e, Space::Media, "thumbnail"));
        let whole = || {
            let image = |e: &&Element| kind(e) || e.get("medium") == Some("image");
            e.elements().filter(|e| is(e, Space::Media, "content")).find(image)
        };
        own.or_else(whole)?.get("url").map(String::from)
    };
    // Some put them into a group, or into what they belong to.
    let inner = || e.elements().filter(|e| space(e) == Space::Media).find_map(media);
    let added = || {
        let rss = e.elements().find(|e| is(e, Space::Rss, "enclosure") && kind(e));
        let atom = || {
            e.elements().find(|e| is(e, Space::Atom, "link") && e.get("rel") == Some("enclosure") && kind(e))
        };
        rss.and_then(|e| e.get("url")).or_else(|| atom()?.get("href")).map(String::from)
    };
    let podcast = || first(e, Space::Itunes, "image")?.get("href").map(String::from);
    media(e).or_else(inner).or_else(added).or_else(podcast)
}

#[cfg(test)]
mod tests;
