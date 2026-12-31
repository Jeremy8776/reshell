//! What Reshell writes where it was started from. Names, texts and mistakes of skins can be a stranger's.
//!
//! Invariant: nothing gets there that a terminal would obey. Such signs can wipe what stands there, write something else in its place,
//! or put a text on the clipboard.
use std::fmt::Display;

/// Not the signs that move the cursor, or turn the direction of writing round.
pub fn shown(c: char) -> bool {
    !c.is_control()
        && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The same text in as many lines, without the other signs.
pub fn plain(text: &str) -> String {
    let good = |c: &char| *c == '\n' || shown(*c);
    text.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(good).collect()
}

pub fn say(what: impl Display) {
    println!("{}", plain(&what.to_string()));
}

/// Something is wrong.
pub fn complain(what: impl Display) {
    eprintln!("{}", plain(&what.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::parse;

    #[test]
    fn a_terminal_gets_no_signs_that_it_obeys() {
        assert_eq!(plain("dock\u{1b}[2J is off\r\nN\u{e9}on\u{202e}\tx"), "dock[2J is off\nN\u{e9}on x");
    }

    #[test]
    fn a_mistake_in_a_skin_can_carry_such_signs() {
        // The name of a colour, with what would put "x" on the clipboard.
        let skin = "[colors]\n\"{\\u001b]52;c;eA==\\u0007\" = \"#ffffff\"\n";
        let says = parse(skin).unwrap_err().to_string();
        assert!(says.contains('\u{1b}'), "{says:?}");
        assert!(!plain(&says).contains(['\u{1b}', '\u{7}']));
    }
}
