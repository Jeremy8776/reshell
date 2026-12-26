//! Finding something by a few letters: which names fit, and which fits best.

/// From here on a name only has the letters in the right order. That helps when nothing else fits.
const LOOSE: u32 = 100;

/// How well a name fits what was typed. Smaller is better, `None` does not fit.
///
/// The start of the name counts most, then the start of a word, the first letters of the words ("vsc" finds
/// Visual Studio Code), something in the middle, and last the letters in the right order.
pub fn fit(name: &str, typed: &str) -> Option<u32> {
    let name = name.to_lowercase();
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() || name.starts_with(&typed) {
        return Some(0);
    }
    if let Some(n) = one(&name, &typed) {
        return Some(n);
    }
    // Several words may come in any order: "code visual".
    let words: Vec<&str> = typed.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    words.into_iter().map(|w| one(&name, w)).try_fold(0, |sum, n| Some(sum + 1 + n?))
}

fn one(name: &str, typed: &str) -> Option<u32> {
    let starts = || name.char_indices().filter(|(i, _)| starts_word(name, *i));
    if starts().any(|(i, _)| name[i..].starts_with(typed)) {
        return Some(1);
    }
    let many = typed.chars().count() > 1;
    let first: String = starts().map(|s| s.1).collect();
    if many && first.contains(typed) {
        return Some(2);
    }
    if name.contains(typed) {
        return Some(3);
    }
    // One missing letter is likely, but a few letters spread over a long name are chance.
    let mut left = name.chars();
    let near = many && typed.chars().all(|c| left.by_ref().take(4).any(|n| n == c));
    near.then_some(LOOSE)
}

fn starts_word(name: &str, at: usize) -> bool {
    let is = name[at..].chars().next().is_some_and(char::is_alphanumeric);
    is && !name[..at].chars().next_back().is_some_and(char::is_alphanumeric)
}

/// The places of the names that fit, the best first. Those that fit equally well keep their order.
pub fn ranked<'a>(names: impl Iterator<Item = &'a str>, typed: &str) -> Vec<usize> {
    let mut all: Vec<(u32, usize)> =
        names.enumerate().filter_map(|(i, n)| Some((fit(n, typed)?, i))).collect();
    all.sort();
    if all.first().is_some_and(|a| a.0 < LOOSE) {
        all.retain(|a| a.0 < LOOSE);
    }
    all.into_iter().map(|a| a.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 8] = [
        "Access",
        "Barcode Reader",
        "Calculator",
        "Notepad",
        "Notepad++",
        "Visual Studio Code",
        "Windows PowerShell",
        "Zoom Workplace",
    ];

    fn find(typed: &str) -> Vec<&'static str> {
        ranked(ALL.into_iter(), typed).into_iter().map(|i| ALL[i]).collect()
    }

    #[test]
    fn the_best_comes_first() {
        assert_eq!(find("note"), ["Notepad", "Notepad++"]);
        assert_eq!(find("code"), ["Visual Studio Code", "Barcode Reader"]);
        assert_eq!(find("VSC"), ["Visual Studio Code"]);
        assert_eq!(find("shell"), ["Windows PowerShell"]);
        assert_eq!(find("code vis"), ["Visual Studio Code"]);
        assert_eq!(find("clcltr"), ["Calculator"], "letters left out");
        assert_eq!(find("ote"), ["Notepad", "Notepad++"], "and not Zoom Workplace");
        assert_eq!(find("  ").len(), ALL.len(), "nothing typed yet");
        assert!(find("xyz").is_empty() && find("code xyz").is_empty());
    }

    #[test]
    fn letters_of_any_kind() {
        assert_eq!(fit("Élan Écran", "éc"), Some(1));
        assert_eq!(fit("メモ帳", "モ"), Some(3));
        assert_eq!(fit("ﬃ", "ff"), None);
        assert_eq!(fit("", "a"), None);
    }
}
