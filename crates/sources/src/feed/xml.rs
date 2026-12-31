//! A small reader for XML from strangers. It knows what feeds need and nothing more.
//!
//! Invariants:
//! - Nothing in a file leads anywhere: a file that brings entities of its own is refused, and one that names a
//!   description somewhere else is read without it. So nothing is ever loaded, and nothing grows while it is read.
//! - It ends soon, whatever comes. There are bounds for how many elements there are, how deep they lie inside each other,
//!   and how many things an element says about itself.
//! - An `&` that belongs to nothing stays as it is, because many feeds have one. Everything else that is wrong is an error.
use super::signs::sign;
use std::rc::Rc;

const DEEPEST: usize = 64;
const MOST_ELEMENTS: usize = 100_000;
/// Of one element.
const MOST_GIVEN: usize = 60;
/// Short names for spaces that count at the same time.
const MOST_SPACES: usize = 100;
/// Letters of the address of a space. It is looked at for every element, and the ones that we know are short.
const LONGEST_SPACE: usize = 200;

#[derive(Debug, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Default, PartialEq)]
pub struct Element {
    /// The address that stands for a set of names. When a file uses a short name without saying what it means, that one.
    pub space: Rc<str>,
    pub name: String,
    /// Names as they are written, and values.
    given: Vec<(String, String)>,
    pub inside: Vec<Node>,
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.given.iter().find(|g| g.0 == name).map(|g| g.1.as_str())
    }
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.inside.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }
    /// All text in it, however deep. Elements are apart by a space.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.add_text(&mut out);
        out
    }
    fn add_text(&self, out: &mut String) {
        for n in &self.inside {
            match n {
                Node::Text(t) => out.push_str(t),
                Node::Element(e) => {
                    out.push(' ');
                    e.add_text(out);
                    out.push(' ');
                }
            }
        }
    }
}

const TORN: &str = "The answer ends in the middle of the feed";
const WRONG: &str = "The answer is not a feed, or it is broken";

/// The one element that holds all others.
pub fn read(text: &str) -> Result<Element, String> {
    let mut r = Reader { rest: text, spaces: vec![], open: vec![], count: 0 };
    loop {
        if let Some(whole) = r.step()? {
            return Ok(whole);
        }
    }
}

struct Reader<'a> {
    rest: &'a str,
    /// The short names that count now, the innermost last.
    spaces: Vec<(&'a str, Rc<str>)>,
    /// Those that have begun, as they are written, and how many short names counted before.
    open: Vec<(&'a str, usize, Element)>,
    count: usize,
}

impl<'a> Reader<'a> {
    /// The text up to `end`, which goes as well.
    fn until(&mut self, end: &str) -> Result<&'a str, String> {
        let at = self.rest.find(end).ok_or(TORN)?;
        let out = &self.rest[..at];
        self.rest = &self.rest[at + end.len()..];
        Ok(out)
    }
    fn skips(&mut self, start: &str) -> bool {
        self.rest.strip_prefix(start).map(|r| self.rest = r).is_some()
    }

    /// One piece further. Gives the whole thing at the end of it. What comes behind that does not count.
    fn step(&mut self) -> Result<Option<Element>, String> {
        let at = self.rest.find('<').ok_or(if self.open.is_empty() { WRONG } else { TORN })?;
        let (text, rest) = self.rest.split_at(at);
        self.rest = rest;
        match self.open.last_mut() {
            Some((.., e)) if !text.is_empty() => add(e, resolved(text)),
            None if !text.trim().is_empty() => return Err(WRONG.into()),
            _ => {}
        }
        if self.skips("<!--") {
            self.until("-->")?;
        } else if self.skips("<?") {
            self.until("?>")?;
        } else if self.skips("<![CDATA[") {
            let t = self.until("]]>")?;
            match self.open.last_mut() {
                Some((.., e)) => add(e, t.into()),
                None => return Err(WRONG.into()),
            }
        } else if self.skips("<!DOCTYPE") || self.skips("<!doctype") {
            // Only a file that wants to trick somebody has rules of its own.
            if !self.open.is_empty() || self.until(">")?.contains('[') {
                return Err(
                    "The answer has rules of its own for its text, which Reshell does not follow".into()
                );
            }
        } else if self.skips("</") {
            let name = self.until(">")?.trim_end();
            let (as_written, spaces, e) = self.open.pop().ok_or(WRONG)?;
            if name != as_written {
                return Err(WRONG.into());
            }
            self.spaces.truncate(spaces);
            return Ok(self.finished(e));
        } else {
            self.rest = &self.rest[1..];
            return self.element();
        }
        Ok(None)
    }

    fn finished(&mut self, e: Element) -> Option<Element> {
        match self.open.last_mut() {
            None => Some(e),
            Some((.., of)) => {
                of.inside.push(Node::Element(e));
                None
            }
        }
    }

    /// From behind its `<`.
    fn element(&mut self) -> Result<Option<Element>, String> {
        self.count += 1;
        if self.count > MOST_ELEMENTS {
            return Err("The feed has too many elements".into());
        }
        if self.open.len() == DEEPEST {
            return Err("The feed has too many things inside each other".into());
        }
        let as_written = self.name()?;
        let before = self.spaces.len();
        let mut given = vec![];
        let closed = loop {
            self.rest = self.rest.trim_start();
            if self.skips(">") {
                break false;
            }
            if self.skips("/>") {
                break true;
            }
            let name = self.name()?;
            self.rest = self.rest.trim_start();
            if !self.skips("=") {
                return Err(WRONG.into());
            }
            self.rest = self.rest.trim_start();
            let quote = if self.skips("\"") {
                "\""
            } else if self.skips("'") {
                "'"
            } else {
                return Err(WRONG.into());
            };
            let value = resolved(self.until(quote)?);
            if given.len() == MOST_GIVEN || self.spaces.len() == MOST_SPACES {
                return Err("An element of the feed says too much about itself".into());
            }
            let space = || value.trim().chars().take(LONGEST_SPACE).collect::<String>().into();
            match name.strip_prefix("xmlns") {
                Some("") => self.spaces.push(("", space())),
                Some(short) if short.starts_with(':') => {
                    self.spaces.push((&short[1..], space()));
                }
                _ => given.push((name.to_string(), value)),
            }
        };
        let (short, name) = as_written.split_once(':').unwrap_or(("", as_written));
        let space = self.spaces.iter().rev().find(|s| s.0 == short).map(|s| s.1.clone());
        let space = space.unwrap_or_else(|| short.into());
        let e = Element { space, name: name.into(), given, inside: vec![] };
        if closed {
            self.spaces.truncate(before);
            return Ok(self.finished(e));
        }
        self.open.push((as_written, before, e));
        Ok(None)
    }

    fn name(&mut self) -> Result<&'a str, String> {
        let odd = |c: char| c.is_whitespace() || c.is_control() || "<>=/\"'&;!?".contains(c);
        let at = self.rest.find(odd).ok_or(TORN)?;
        let (name, rest) = self.rest.split_at(at);
        self.rest = rest;
        if name.is_empty() || name.len() > 200 { Err(WRONG.into()) } else { Ok(name) }
    }
}

fn add(e: &mut Element, text: String) {
    match e.inside.last_mut() {
        Some(Node::Text(t)) => t.push_str(&text),
        _ => e.inside.push(Node::Text(text)),
    }
}

/// With every sign that is written as a name or as a number.
pub fn resolved(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        // The longest name that counts is shorter than this.
        let end = rest.bytes().take(12).position(|b| b == b';');
        match end.and_then(|end| Some((sign(&rest[..end])?, end))) {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => out.push('&'),
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_have_names_values_and_text() {
        let e = read(
            "\u{feff}<?xml version='1.0'?><!-- a <b> --><!DOCTYPE rss PUBLIC \"x\" \"http://evil.example/x.dtd\">\n\
             <a xmlns='urn:one' xmlns:m=\"urn:two\"><b x = '1 &amp; 2' y=\"it's\"/>one<![CDATA[ <&amp;> ]]>&#x41;&#66;\
             <m:c xmlns='urn:three'><d/></m:c ><z:q/></a> and more"
                .trim_start_matches('\u{feff}'),
        )
        .unwrap();
        assert_eq!((&*e.space, &e.name[..]), ("urn:one", "a"));
        let all: Vec<_> = e.elements().map(|e| (&*e.space, &e.name[..])).collect();
        assert_eq!(all, [("urn:one", "b"), ("urn:two", "c"), ("z", "q")]);
        let b = e.elements().next().unwrap();
        assert_eq!((b.get("x"), b.get("y"), b.get("z")), (Some("1 & 2"), Some("it's"), None));
        assert_eq!(e.text().split_whitespace().collect::<Vec<_>>(), ["one", "<&amp;>", "AB"]);
        assert_eq!(&*e.elements().nth(1).unwrap().elements().next().unwrap().space, "urn:three");
    }

    #[test]
    fn a_file_with_rules_of_its_own_is_refused() {
        // Each of them grows a thousand times, or reads a file of the person.
        let laughs = "<!DOCTYPE l [<!ENTITY a \"ha\"><!ENTITY b \"&a;&a;\">]><l>&b;</l>";
        let file = "<!DOCTYPE l [<!ENTITY x SYSTEM \"file:///C:/Windows/win.ini\">]><l>&x;</l>";
        for bad in [laughs, file] {
            assert!(read(bad).unwrap_err().contains("rules of its own"), "{bad}");
        }
        // A name that nobody explained stays as it is written.
        assert_eq!(read("<l>&x; &b & c &</l>").unwrap().text(), "&x; &b & c &");
    }

    #[test]
    fn what_is_broken_is_an_error_and_never_a_hang() {
        for bad in [
            "",
            "x",
            "<",
            "<a",
            "<a>",
            "<a><b></a></b>",
            "<a b></a>",
            "<a b=c></a>",
            "<a b='></a>",
            "<a></b>",
            "</a>",
            "<a><!-- </a>",
            "<a><![CDATA[ </a>",
            "<![CDATA[a]]>",
            "<?xml",
            "< a></a>",
            "<a/ >",
            "{\"a\":1}",
            "<a>&#x;",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
        let whole = "<a><b c='1'>x &amp; y</b><![CDATA[z]]><!-- n --><d/></a>";
        for end in 0..whole.len() {
            assert!(read(&whole[..end]).is_err(), "{end}");
        }
        let deep = |n: usize| format!("{}{}", "<a>".repeat(n), "</a>".repeat(n));
        assert!(read(&deep(DEEPEST)).is_ok());
        assert!(read(&deep(DEEPEST + 1)).unwrap_err().contains("inside each other"));
        assert!(read(&"<a>".repeat(300_000)).is_err());
        let many = |n: usize| format!("<a>{}</a>", "<b/>".repeat(n));
        assert!(read(&many(MOST_ELEMENTS - 1)).is_ok());
        assert!(read(&many(MOST_ELEMENTS)).unwrap_err().contains("too many elements"));
        let given: String = (0..=MOST_GIVEN).map(|i| format!(" x{i}=''")).collect();
        assert!(read(&format!("<a{given}/>")).unwrap_err().contains("too much"));
        let spaces: String = (0..=MOST_SPACES).map(|i| format!("<a xmlns:x{i}='u'>")).collect();
        assert!(read(&spaces).is_err());
    }
}
