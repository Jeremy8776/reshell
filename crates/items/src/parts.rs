//! The lines of a calendar file, and the blocks that they make: `BEGIN:VEVENT` to `END:VEVENT`.

/// `NAME;PARAM=value:the rest`.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Block {
    pub name: String,
    pub lines: Vec<Line>,
    pub inner: Vec<Block>,
}

/// Blocks inside each other. A calendar has three.
const DEEPEST: usize = 6;
/// Bytes of one line, put together.
const LONGEST: usize = 100_000;

impl Line {
    fn parse(s: &str) -> Option<Line> {
        // A : or ; between quotes belongs to a parameter.
        let (mut quoted, mut cuts, mut end) = (false, vec![], None);
        for (i, c) in s.char_indices() {
            match c {
                '"' => quoted = !quoted,
                ';' if !quoted => cuts.push(i),
                ':' if !quoted => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let end = end?;
        let name = &s[..cuts.first().copied().unwrap_or(end)];
        let ends = cuts.iter().skip(1).copied().chain([end]);
        let param = |(from, to): (&usize, usize)| {
            let (n, v) = s[from + 1..to].split_once('=')?;
            Some((n.to_ascii_uppercase(), v.trim_matches('"').to_string()))
        };
        let params = cuts.iter().zip(ends).filter_map(param).collect();
        Some(Line { name: name.trim().to_ascii_uppercase(), params, value: s[end + 1..].to_string() })
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.iter().find(|p| p.0 == name).map(|p| p.1.as_str())
    }

    /// A text as it is meant.
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(self.value.len());
        let mut all = self.value.chars();
        while let Some(c) = all.next() {
            match c {
                '\\' => match all.next() {
                    Some('n' | 'N') => out.push('\n'),
                    Some(c) => out.push(c),
                    None => {}
                },
                c => out.push(c),
            }
        }
        out
    }
}

impl Block {
    pub fn line(&self, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name)
    }
    pub fn lines<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Line> {
        self.lines.iter().filter(move |l| l.name == name)
    }
    pub fn value(&self, name: &str) -> Option<&str> {
        self.line(name).map(|l| l.value.trim())
    }
}

/// All blocks of the calendars in this file. One that has no end is left out.
pub fn blocks(text: &str) -> Vec<Block> {
    let mut out = vec![];
    let mut open: Vec<Block> = vec![];
    // Inside something that is too deep, only its end counts.
    let mut skipped = 0usize;
    let mut each = |s: &str| {
        let Some(l) = Line::parse(s) else { return };
        match &l.name[..] {
            "BEGIN" if skipped > 0 || open.len() == DEEPEST => skipped += 1,
            "END" if skipped > 0 => skipped -= 1,
            "BEGIN" => {
                open.push(Block { name: l.value.trim().to_ascii_uppercase(), ..Default::default() });
            }
            "END" => {
                let name = l.value.trim().to_ascii_uppercase();
                // One that was cut off ends with the block around it.
                let Some(at) = open.iter().rposition(|b| b.name == name) else { return };
                open.truncate(at + 1);
                let Some(done) = open.pop() else { return };
                match open.last_mut() {
                    Some(b) => b.inner.push(done),
                    None => out.extend(done.inner),
                }
            }
            _ if skipped > 0 => {}
            _ => {
                if let Some(b) = open.last_mut() {
                    b.lines.push(l);
                }
            }
        }
    };
    let mut whole = String::new();
    for s in text.lines() {
        let s = s.strip_suffix('\r').unwrap_or(s);
        match s.strip_prefix([' ', '\t']) {
            Some(more) if whole.len() < LONGEST => whole.push_str(more),
            Some(_) => {}
            None => {
                each(&whole);
                whole.clear();
                whole.push_str(s);
            }
        }
    }
    each(&whole);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_put_together_and_taken_apart() {
        let l = Line::parse("dtstart;TZID=\"Home: it's; here\";VALUE=DATE:20270103T1:2").unwrap();
        assert_eq!(
            (&l.name[..], l.param("TZID"), l.param("VALUE")),
            ("DTSTART", Some("Home: it's; here"), Some("DATE"))
        );
        assert_eq!(l.value, "20270103T1:2");
        assert_eq!(Line::parse("no colon"), None);
        assert_eq!(Line::parse(r"A:one\, two\; \\ three\nfour\").unwrap().text(), "one, two; \\ three\nfour");
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Long\r\n er \r\n\tname é\r\nBEGIN:VALARM\r\nSUMMARY:no\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let all = blocks(text);
        assert_eq!((all.len(), all[0].value("SUMMARY"), all[0].inner.len()), (1, Some("Longer name é"), 1));
    }

    #[test]
    fn a_broken_file_ends_soon() {
        assert!(blocks("END:VEVENT\nEND:VCALENDAR\n:\n;:\nBEGIN:VEVENT").is_empty());
        let deep = format!("{}{}", "BEGIN:X\n".repeat(50_000), "END:X\n".repeat(50_000));
        assert_eq!(blocks(&deep).len(), 1);
        // The event was cut off, and the calendar still ends.
        assert!(blocks("BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:x\nEND:VCALENDAR").is_empty());
        let long = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:x\n{}END:VEVENT\nEND:VCALENDAR",
            " yyyyyyyyyy\n".repeat(100_000)
        );
        assert!(blocks(&long)[0].value("SUMMARY").unwrap().len() <= LONGEST + 10);
    }
}
