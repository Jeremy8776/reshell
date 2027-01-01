//! Short names for devices. Windows calls one "Headphones (HyperX Cloud Alpha)", and what sets it apart is the part in brackets.
//! With another one it is the part before them, as in "Sonar - Gaming (Sonar Virtual Audio Device)".
//!
//! After `short_name` of Mixer by Matisse Duffield (https://github.com/matisseduffield/mixer, MIT).
use super::Voice;

/// Words of Windows that say only which sort of thing it is.
const PLAIN: [&str; 16] = [
    "headphones",
    "headset",
    "speakers",
    "speaker",
    "headset earphone",
    "digital output",
    "digital audio",
    "line out",
    "output",
    "earphones",
    "microphone",
    "microphone array",
    "headset microphone",
    "internal microphone",
    "mic in",
    "line in",
];
/// Parts of a computer. Their names say less than "Speakers" does.
const CHIPS: [&str; 9] = [
    "realtek",
    "high definition audio",
    "hd audio",
    "conexant",
    "synaptics",
    "cirrus",
    "smart sound",
    "display audio",
    "usb audio",
];

/// What it is, and in the last brackets what it is part of. Both can have brackets of their own.
fn halves(full: &str) -> Option<(&str, &str)> {
    let rest = full.strip_suffix(')')?;
    let mut open = 1;
    let (at, _) = rest.char_indices().rev().find(|(_, c)| {
        open += i32::from(*c == ')') - i32::from(*c == '(');
        open == 0
    })?;
    Some((rest[..at].trim_end(), rest[at + 1..].trim()))
}

/// Without the number that Windows gives to a second one of the same, as in "2- Yeti X" and "1 - LG ULTRAGEAR".
fn uncounted(t: &str) -> &str {
    let rest = t.trim_start_matches(|c: char| c.is_ascii_digit());
    let after = rest.trim_start().strip_prefix('-').map(str::trim).filter(|a| !a.is_empty());
    if rest.len() == t.len() { t } else { after.unwrap_or(t) }
}

fn one(full: &str) -> &str {
    let Some((what, of)) = halves(full) else { return full };
    let (what, of) = (uncounted(what), uncounted(of));
    let has = |t: &str, words: &[&str]| words.iter().any(|w| t.to_lowercase().contains(w));
    let says_more = PLAIN.contains(&&what.to_lowercase()[..]) && !has(of, &CHIPS);
    if what.is_empty() || says_more && !of.is_empty() { of } else { what }
}

/// Those that would be called the same keep their whole names.
pub fn short(mut all: Vec<Voice>) -> Vec<Voice> {
    let new: Vec<String> = all.iter().map(|v| one(&v.name).to_string()).collect();
    for (v, n) in all.iter_mut().zip(&new) {
        if !n.is_empty() && new.iter().filter(|o| *o == n).count() == 1 {
            v.name.clone_from(n);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(all: &[&str]) -> Vec<String> {
        let all = all.iter().map(|n| Voice { name: n.to_string(), ..Default::default() }).collect();
        short(all).into_iter().map(|v| v.name).collect()
    }

    #[test]
    fn a_device_is_called_by_what_sets_it_apart() {
        let all = [
            ("Headphones (HyperX Cloud Alpha)", "HyperX Cloud Alpha"),
            ("Speakers (2- Yeti X)", "Yeti X"),
            ("Sonar - Gaming (Sonar Virtual Audio Device)", "Sonar - Gaming"),
            ("1 - LG ULTRAGEAR (AMD High Definition Audio Device)", "LG ULTRAGEAR"),
            ("Speakers (Realtek(R) Audio)", "Speakers"),
            ("Digital Audio (S/PDIF) (High Definition Audio Device)", "Digital Audio (S/PDIF)"),
            ("3", "3"),
            ("Desk ()", "Desk"),
            ("odd)", "odd)"),
        ];
        all.iter().for_each(|(full, is)| assert_eq!(names(&[full]), [*is]));
    }

    #[test]
    fn two_of_the_same_keep_their_whole_names() {
        let two = ["Speakers (Realtek Audio)", "Speakers (USB Audio)"];
        assert_eq!(names(&two), two);
        assert_eq!(names(&["Headset (Pro X)", "Speakers (Yeti)"]), ["Pro X", "Yeti"]);
    }
}
