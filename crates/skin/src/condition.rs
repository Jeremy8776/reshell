//! What stands after `when`: `hover`, `cpu > 80`, `calendar.open and not hover`.
use crate::value::{Name, Scope, Val, came_later};

#[derive(Clone, Debug, PartialEq)]
pub enum Cond {
    /// A state, of something with a name or of the thing itself.
    State(Option<String>, String),
    /// A value that is not empty, zero or false.
    Value(Name),
    Compare(Term, Op, Term),
    Not(Box<Cond>),
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    Name(Name),
    Fixed(Val),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Less,
    LessOrSame,
    More,
    MoreOrSame,
    Same,
    Differs,
}

/// States the program switches by itself.
pub const BUILT_IN: [&str; 14] = [
    "hover",
    "pressed",
    "dragged",
    "open",
    "closed",
    "focus",
    "first",
    "last",
    "picked",
    "chosen",
    "undoable",
    "maximised",
    "receiving",
    "takes_folders",
];

/// More would be a mistake, and very deep nesting could exhaust the stack.
const MOST_WORDS: usize = 60;

/// A state, with the name of what it belongs to, or else a value.
pub type Seen<'c> = Result<(Option<&'c str>, &'c str), &'c Name>;

impl Cond {
    pub fn parse(s: &str) -> Result<Cond, String> {
        let words = words(s)?;
        if words.is_empty() {
            return Err("a condition is empty".into());
        }
        if words.len() > MOST_WORDS {
            return Err("this condition is too long".into());
        }
        let mut p = Parser { words: &words, at: 0 };
        let c = p.either()?;
        match p.words.get(p.at) {
            None => Ok(c),
            Some(w) => Err(format!("\"{}\" is not expected here. Join conditions with and, or", w.text())),
        }
    }

    pub fn holds(&self, state: &dyn Fn(Option<&str>, &str) -> bool, scope: &Scope) -> bool {
        match self {
            Cond::State(of, s) => state(of.as_deref(), s),
            Cond::Value(n) => n.get(scope).holds(),
            Cond::Compare(a, op, b) => op.compare(&a.get(scope), &b.get(scope)),
            Cond::Not(c) => !c.holds(state, scope),
            Cond::And(a, b) => a.holds(state, scope) && b.holds(state, scope),
            Cond::Or(a, b) => a.holds(state, scope) || b.holds(state, scope),
        }
    }

    /// A panel can be called `battery` and have a state `left`. Where there is nothing of that name, `battery.left` is the
    /// value. `known`: whether there is.
    pub fn settled(self, known: &dyn Fn(&str) -> bool) -> Cond {
        let both = |a: Box<Cond>, b: Box<Cond>| (Box::new(a.settled(known)), Box::new(b.settled(known)));
        match self {
            Cond::State(Some(of), s) if !known(&of) => {
                let whole = format!("{of}.{s}");
                match Name::parse(&whole) {
                    Ok(n) if came_later(&whole) => Cond::Value(n),
                    _ => Cond::State(Some(of), s),
                }
            }
            Cond::Not(c) => Cond::Not(Box::new(c.settled(known))),
            Cond::And(a, b) => {
                let (a, b) = both(a, b);
                Cond::And(a, b)
            }
            Cond::Or(a, b) => {
                let (a, b) = both(a, b);
                Cond::Or(a, b)
            }
            c => c,
        }
    }

    /// Call `f` for each state and each value in it.
    pub fn visit<'c>(&'c self, f: &mut dyn FnMut(Seen<'c>)) {
        match self {
            Cond::State(of, s) => f(Ok((of.as_deref(), s))),
            Cond::Value(n) => f(Err(n)),
            Cond::Compare(a, _, b) => {
                for t in [a, b] {
                    if let Term::Name(n) = t {
                        f(Err(n));
                    }
                }
            }
            Cond::Not(c) => c.visit(f),
            Cond::And(a, b) | Cond::Or(a, b) => {
                a.visit(f);
                b.visit(f);
            }
        }
    }
}

impl Term {
    fn get(&self, s: &Scope) -> Val {
        match self {
            Term::Name(n) => n.get(s),
            Term::Fixed(v) => v.clone(),
        }
    }
}

impl Op {
    /// A value that is not there yet is neither more nor less than anything.
    fn compare(self, a: &Val, b: &Val) -> bool {
        if let (Val::Text(a), Val::Text(b)) = (a, b) {
            return match self {
                Op::Same => a == b,
                Op::Differs => a != b,
                _ => false,
            };
        }
        let (Some(a), Some(b)) = (a.number(), b.number()) else { return self == Op::Differs };
        match self {
            Op::Less => a < b,
            Op::LessOrSame => a <= b,
            Op::More => a > b,
            Op::MoreOrSame => a >= b,
            Op::Same => a == b,
            Op::Differs => a != b,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Word {
    Name(String),
    Num(f64),
    Text(String),
    Op(Op),
    Open,
    Close,
}

impl Word {
    fn text(&self) -> String {
        match self {
            Word::Name(n) => n.clone(),
            Word::Num(n) => n.to_string(),
            Word::Text(t) => format!("'{t}'"),
            Word::Op(_) => "a comparison".into(),
            Word::Open => "(".into(),
            Word::Close => ")".into(),
        }
    }
}

fn words(s: &str) -> Result<Vec<Word>, String> {
    let mut out = vec![];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        let mut then = |next: char| it.next_if_eq(&next).is_some();
        out.push(match c {
            c if c.is_whitespace() => continue,
            '(' => Word::Open,
            ')' => Word::Close,
            '<' => Word::Op(if then('=') { Op::LessOrSame } else { Op::Less }),
            '>' => Word::Op(if then('=') { Op::MoreOrSame } else { Op::More }),
            '=' => {
                then('=');
                Word::Op(Op::Same)
            }
            '!' if then('=') => Word::Op(Op::Differs),
            '"' | '\'' => {
                let mut t = String::new();
                loop {
                    match it.next() {
                        Some(e) if e == c => break,
                        Some(e) => t.push(e),
                        None => return Err(format!("a text in a condition is missing its closing {c}")),
                    }
                }
                Word::Text(t)
            }
            c if c.is_ascii_digit() || c == '-' => {
                let mut t = c.to_string();
                while let Some(d) = it.next_if(|d| d.is_ascii_digit() || *d == '.') {
                    t.push(d);
                }
                Word::Num(t.parse().map_err(|_| format!("\"{t}\" is not a number"))?)
            }
            c if c.is_alphabetic() || c == '_' => {
                let mut t = c.to_string();
                while let Some(d) = it.next_if(|d| d.is_alphanumeric() || *d == '_' || *d == '.') {
                    t.push(d);
                }
                Word::Name(t)
            }
            c => return Err(format!("\"{c}\" has no meaning in a condition")),
        });
    }
    Ok(out)
}

struct Parser<'a> {
    words: &'a [Word],
    at: usize,
}

impl Parser<'_> {
    fn next(&mut self) -> Option<&Word> {
        self.at += 1;
        self.words.get(self.at - 1)
    }
    fn skip(&mut self, word: &str) -> bool {
        let is = matches!(self.words.get(self.at), Some(Word::Name(n)) if n == word);
        self.at += is as usize;
        is
    }
    fn either(&mut self) -> Result<Cond, String> {
        let mut c = self.both()?;
        while self.skip("or") {
            c = Cond::Or(Box::new(c), Box::new(self.both()?));
        }
        Ok(c)
    }
    fn both(&mut self) -> Result<Cond, String> {
        let mut c = self.one()?;
        while self.skip("and") {
            c = Cond::And(Box::new(c), Box::new(self.one()?));
        }
        Ok(c)
    }
    fn one(&mut self) -> Result<Cond, String> {
        if self.skip("not") {
            return Ok(Cond::Not(Box::new(self.one()?)));
        }
        if self.words.get(self.at) == Some(&Word::Open) {
            self.at += 1;
            let c = self.either()?;
            return match self.next() {
                Some(Word::Close) => Ok(c),
                _ => Err("a ( is missing its closing )".into()),
            };
        }
        let first = self.next().cloned().ok_or("a condition stops too early")?;
        if let Some(Word::Op(op)) = self.words.get(self.at) {
            let op = *op;
            self.at += 1;
            let second = self.next().cloned().ok_or("a comparison needs a value on both sides")?;
            return Ok(Cond::Compare(term(first)?, op, term(second)?));
        }
        let Word::Name(n) = first else {
            return Err(format!("{} is not a condition by itself", first.text()));
        };
        if let Some(v) = Name::parse(&n).ok().filter(|_| !came_later(&n)) {
            return Ok(Cond::Value(v));
        }
        if ["my.", "item.", "data.", "ask."].iter().any(|p| n.starts_with(p)) {
            return Err(Name::parse(&n).unwrap_err());
        }
        match n.split_once('.') {
            None => Ok(Cond::State(None, n)),
            Some((of, s)) if !of.is_empty() && !s.is_empty() && !s.contains('.') => {
                Ok(Cond::State(Some(of.into()), s.into()))
            }
            _ => Err(format!("\"{n}\" must be a name, a dot and a state")),
        }
    }
}

fn term(w: Word) -> Result<Term, String> {
    match w {
        Word::Name(n) => Name::parse(&n).map(Term::Name),
        Word::Num(n) => Ok(Term::Fixed(Val::Num(n))),
        Word::Text(t) => Ok(Term::Fixed(Val::Text(t))),
        w => Err(format!("{} cannot be compared", w.text())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Data, Fed, Record, World};

    fn holds(s: &str) -> bool {
        let data = Data { cpu: Some(85), ..Default::default() };
        let my = Record::from([("name".into(), Val::Text("Bo".into())), ("n".into(), Val::Num(2.0))]);
        let world = World::of(&data);
        let scope = Scope { world: &world, my: &my, ask: &my, fed: &Fed::new(), item: None, more: 0 };
        let state = |of: Option<&str>, s: &str| matches!((of, s), (None, "hover") | (Some("today"), "open"));
        Cond::parse(s).unwrap_or_else(|e| panic!("{s}: {e}")).holds(&state, &scope)
    }

    #[test]
    fn states_values_and_words() {
        for yes in [
            "hover",
            "not pressed",
            "today.open and hover",
            "pressed or hover",
            "cpu > 80",
            "cpu>=85",
            "cpu = 85",
            "my.name == 'Bo'",
            "my.n",
            "not (pressed or cpu < 80)",
            "pressed and pressed or hover",
            "my.none != 3",
            "-1 < my.n",
            "data.x.waiting and not data.x.y",
        ] {
            assert!(holds(yes), "{yes}");
        }
        for no in ["pressed", "today.open and pressed", "cpu > 85", "memory > 0", "my.none", "my.name > 1"] {
            assert!(!holds(no), "{no}");
        }
    }

    #[test]
    fn mistakes_are_explained() {
        for (s, part) in [
            ("", "empty"),
            ("hover hover", "not expected"),
            ("cpu >", "both sides"),
            ("(hover", "closing )"),
            ("gpu > 3", "not a value"),
            ("3", "by itself"),
            ("hover &", "no meaning"),
            ("my.a.b", "not a name"),
            ("a.b.c", "a dot and a state"),
            ("data.open", "the name of a source"),
            ("cpu > 'x", "closing '"),
            ("not", "too early"),
        ] {
            let e = Cond::parse(s).unwrap_err();
            assert!(e.contains(part), "{s}: {e}");
        }
        assert!(Cond::parse(&"(".repeat(100_000)).is_err());
    }
}
