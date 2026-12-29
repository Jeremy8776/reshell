//! What a program writes to ask the person something, for `asks`.
//!
//! Invariants:
//! - Nothing is shortened. Whoever answers has to see all of it, so what is too long is refused, and the program is told.
//! - Letters that nobody can see, or that put others into another order, are shown as a mark. A command could look like another one.
use crate::json::{at, item, whole};
use windows::Data::Json::{IJsonValue, JsonValueType};

/// Buttons of one question.
pub const MOST_ANSWERS: usize = crate::toast_buttons::MOST_BUTTONS;
const NAMES: [&str; 5] = ["app", "title", "text", "buttons", "program"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    /// Who asks, as the person knows it.
    pub app: String,
    pub title: String,
    /// Can have several lines, or be empty.
    pub text: String,
    pub buttons: Vec<String>,
    /// What Windows calls the program, for its icon and to open it. Can be empty.
    pub program: String,
}

fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

fn clean(t: &str, lines: bool) -> String {
    let t = t.trim().replace("\r\n", "\n").replace('\t', "    ");
    t.chars().map(|c| if unseen(c) && !(lines && c == '\n') { '\u{fffd}' } else { c }).collect()
}

fn text(v: Option<IJsonValue>, name: &str, most: usize, lines: bool) -> Result<String, String> {
    let Some(v) = v else { return Ok(String::new()) };
    let got = (v.ValueType() == Ok(JsonValueType::String)).then(|| v.GetString().ok()).flatten();
    let got = clean(&got.ok_or(format!("\"{name}\" has to be a text"))?.to_string_lossy(), lines);
    match got.chars().count() {
        n if n > most => Err(format!("\"{name}\" has {n} characters, and {most} is the most")),
        _ => Ok(got),
    }
}

impl Question {
    /// `{"app": "Backup", "title": "Overwrite?", "text": "...", "buttons": ["Yes", "No"], "program": "..."}`
    pub fn read(json: &[u8]) -> Result<Question, String> {
        let all = whole(json).map_err(|_| "The question is not JSON")?;
        let o = all
            .GetObject()
            .map_err(|_| "The question has to be an object, such as {\"title\": \"Go on?\"}")?;
        for pair in &o {
            let name = pair.Key().unwrap_or_default().to_string();
            if !NAMES.contains(&&name[..]) {
                return Err(format!("There is no \"{name}\" in a question. It has {}", NAMES.join(", ")));
            }
        }
        let get = |name: &str| at(&all, &[name.to_string()]);
        let title = text(get("title"), "title", 200, false)?;
        if title.is_empty() {
            return Err("A question needs a \"title\"".into());
        }
        let list = get("buttons")
            .and_then(|b| b.GetArray().ok())
            .ok_or("A question needs \"buttons\", as a list")?;
        let mut buttons: Vec<String> = vec![];
        for i in 0..=MOST_ANSWERS {
            let Some(b) = item(&list, i) else { break };
            let word = text(Some(b), "buttons", 60, false)?;
            if word.is_empty() || buttons.contains(&word) {
                return Err("Each button needs a word of its own".into());
            }
            buttons.push(word);
        }
        if !(1..=MOST_ANSWERS).contains(&buttons.len()) {
            return Err(format!("A question has 1 to {MOST_ANSWERS} buttons"));
        }
        Ok(Question {
            app: text(get("app"), "app", 60, false)?,
            title,
            text: text(get("text"), "text", 1000, true)?,
            buttons,
            program: text(get("program"), "program", 300, false)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_read() {
        let q = Question::read(
            "\u{feff}{\"app\":\"Backup\",\"title\":\" Go on? \",\"text\":\"a\\r\\nb\\tc\",\"buttons\":[\"Yes\",\"No\"]}".as_bytes(),
        );
        let want = Question {
            app: "Backup".into(),
            title: "Go on?".into(),
            text: "a\nb    c".into(),
            buttons: vec!["Yes".into(), "No".into()],
            program: String::new(),
        };
        assert_eq!(q, Ok(want));
    }

    #[test]
    fn nothing_is_shortened_or_hidden() {
        let with = |text: &str| {
            Question::read(format!("{{\"title\":\"t\",\"buttons\":[\"a\"],\"text\":\"{text}\"}}").as_bytes())
        };
        assert!(with(&"é".repeat(1000)).is_ok());
        assert!(with(&"é".repeat(1001)).unwrap_err().contains("1001 characters"));
        // Letters that would turn the order of others around.
        assert_eq!(with("del \u{202e}cod.exe").unwrap().text, "del \u{fffd}cod.exe");
        assert_eq!(with("a\\u0007b\\u200bc").unwrap().text, "a\u{fffd}b\u{fffd}c");
    }

    #[test]
    fn mistakes_are_explained() {
        for (json, what) in [
            ("", "not JSON"),
            ("[1]", "has to be an object"),
            ("{\"buttons\":[\"a\"]}", "needs a \"title\""),
            ("{\"title\":\"t\"}", "needs \"buttons\""),
            ("{\"title\":\"t\",\"buttons\":[]}", "1 to 5"),
            ("{\"title\":\"t\",\"buttons\":[\"1\",\"2\",\"3\",\"4\",\"5\",\"6\"]}", "1 to 5"),
            ("{\"title\":\"t\",\"buttons\":[\"a\",\"a\"]}", "of its own"),
            ("{\"title\":\"t\",\"buttons\":[1]}", "has to be a text"),
            ("{\"title\":1,\"buttons\":[\"a\"]}", "\"title\" has to be a text"),
            ("{\"titel\":\"t\",\"buttons\":[\"a\"]}", "no \"titel\""),
        ] {
            let e = Question::read(json.as_bytes()).expect_err(json);
            assert!(e.contains(what), "{json}: {e}");
        }
    }
}
