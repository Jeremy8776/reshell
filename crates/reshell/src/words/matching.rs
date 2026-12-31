//! Texts with places for values, such as `{name} opens it`: which places a text has, a text with its values in it, and the other
//! way round, the values out of a sentence that somebody else has put together.
//!
//! The way round is for sentences of parts that know nothing of languages. It can only find what stands in the sentence, so a
//! translation never shows a value that the English did not.

/// The names of its places, in alphabetical order, each as often as it is there. `None`: a bracket has no partner.
pub fn places(text: &str) -> Option<Vec<&str>> {
    let mut out = vec![];
    for (_, place) in pieces(text)? {
        out.extend(place);
    }
    out.sort();
    Some(out)
}

/// The text cut at its places: what stands before each, and its name. The last piece has none.
fn pieces(text: &str) -> Option<Vec<(&str, Option<&str>)>> {
    let (mut out, mut rest) = (vec![], text);
    while let Some(at) = rest.find('{') {
        let end = at + rest[at..].find('}')?;
        let (before, name) = (&rest[..at], &rest[at + 1..end]);
        if before.contains('}') || name.contains('{') {
            return None;
        }
        out.push((before, Some(name)));
        rest = &rest[end + 1..];
    }
    out.push((rest, None));
    (!rest.contains('}')).then_some(out)
}

/// The text with these values in its places. Brackets in a value mean nothing.
pub fn fill(text: &str, values: &[(&str, String)]) -> String {
    let Some(pieces) = pieces(text) else { return text.into() };
    let mut out = String::new();
    for (before, place) in pieces {
        out += before;
        if let Some(name) = place {
            out += values.iter().find(|v| v.0 == name).map_or("", |v| &v.1);
        }
    }
    out
}

/// The values that this sentence has in the places of the text. `None`: it is another sentence.
pub fn values<'a>(text: &'a str, sentence: &str) -> Option<Vec<(&'a str, String)>> {
    let (mut out, mut rest, mut open) = (vec![], sentence, None);
    let pieces = pieces(text)?;
    let last = pieces.len() - 1;
    for (i, (before, place)) in pieces.into_iter().enumerate() {
        // The end of the text has to be the end of the sentence, and anything else comes as early as it can.
        let at = match open {
            None => rest.starts_with(before).then_some(0)?,
            Some(_) if i == last => {
                rest.len().checked_sub(before.len()).filter(|_| rest.ends_with(before))?
            }
            Some(_) => rest.find(before).filter(|_| !before.is_empty())?,
        };
        if let Some(name) = open {
            out.push((name, Some(&rest[..at]).filter(|v| !v.is_empty())?.to_string()));
        }
        (rest, open) = (&rest[at + before.len()..], place);
    }
    rest.is_empty().then_some(out)
}

/// How much of the text is not a place. Of two that fit, the one that says more is meant.
pub fn weight(text: &str) -> usize {
    pieces(text).map_or(0, |p| p.iter().map(|p| p.0.len()).sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_can_change_their_places() {
        let values = [("a", "one".to_string()), ("b", "{a}".to_string())];
        assert_eq!(fill("{b}, not {a}.", &values), "{a}, not one.");
        assert_eq!((fill("plain", &values), fill("{c}!", &values)), ("plain".into(), "!".into()));
    }

    #[test]
    fn the_places_of_a_text_are_known() {
        assert_eq!(places("{b} and {a} and {b}"), Some(vec!["a", "b", "b"]));
        assert_eq!(places("nothing"), Some(vec![]));
        for odd in ["{a", "a}", "{a{b}}", "} {"] {
            assert_eq!(places(odd), None, "{odd}");
        }
    }

    #[test]
    fn values_are_found_in_a_sentence() {
        let of = |text: &'static str, sentence: &str| {
            values(text, sentence)
                .map(|v| v.into_iter().map(|v| format!("{}={}", v.0, v.1)).collect::<Vec<_>>())
        };
        let some = |all: &[&str]| Some(all.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(of("{what} is in it twice", "a.png is in it twice"), some(&["what=a.png"]));
        assert_eq!(of("no {a} in {b}", "no skin in x in y"), some(&["a=skin", "b=x in y"]));
        assert_eq!(of("the end", "the end"), some(&[]));
        for other in ["is in it twice", "a is in it twice or more", "A is in it"] {
            assert_eq!(of("{what} is in it twice", other), None, "{other}");
        }
        // Nobody could tell where one ends.
        assert_eq!(of("{a}{b}", "ab"), None);
    }
}
