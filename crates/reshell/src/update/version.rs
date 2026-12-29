//! Versions of Reshell, such as `0.2.0`, and which of two is newer. A release has the tag `v` and its version, which
//! `docs/RELEASING.md` and the workflow see to. Any other tag is no version of ours.
use std::fmt;

/// The order of the fields makes the order of the versions: `0.2.0-beta` comes before `0.2.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [u32; 3],
    /// Not one to try out, such as `0.2.0-beta`. shortcut: two of those with the same numbers count as the same, which is
    /// enough while no such version is ever offered.
    finished: bool,
}

impl Version {
    /// The one of this program.
    pub fn mine() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml has a version")
    }

    pub fn parse(text: &str) -> Option<Version> {
        // What stands behind a + says how it was built, and makes it neither newer nor older.
        let text = text.split_once('+').map_or(text, |t| t.0);
        let (numbers, more) = text.split_once('-').map_or((text, None), |(n, m)| (n, Some(m)));
        if more.is_some_and(str::is_empty) {
            return None;
        }
        let mut all = numbers.split('.').map(number);
        let numbers = [all.next()??, all.next()??, all.next()??];
        all.next().is_none().then_some(Version { numbers, finished: more.is_none() })
    }

    /// Of a release for everybody. Only what would be written the same way again: the address of its page is made from
    /// it, and the settings keep it.
    pub fn of_release(text: &str) -> Option<Version> {
        Version::parse(text).filter(|v| v.finished && v.to_string() == text)
    }

    pub fn of_tag(tag: &str) -> Option<Version> {
        Version::of_release(tag.strip_prefix('v')?)
    }

    pub fn tag(&self) -> String {
        format!("v{self}")
    }
}

fn number(text: &str) -> Option<u32> {
    // `parse` alone would take "+1" as well.
    text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse().ok())?
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [a, b, c] = self.numbers;
        write!(f, "{a}.{b}.{c}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_compared_as_numbers() {
        let in_order =
            ["0.1.0-beta", "0.1.0", "0.1.9", "0.1.10", "0.2.0", "0.10.0", "1.0.0-rc.1", "1.0.0", "10.0.0"];
        let all: Vec<Version> = in_order.iter().map(|v| Version::parse(v).unwrap()).collect();
        assert!(all.is_sorted_by(|a, b| a < b), "{all:?}");
        assert_eq!(Version::parse("1.2.3+5"), Version::parse("1.2.3"));
        assert!(env!("CARGO_PKG_VERSION").starts_with(&Version::mine().to_string()));
    }

    #[test]
    fn what_is_no_version_is_none() {
        for odd in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1..3",
            "+1.2.3",
            "1.+2.3",
            "-1.2.3",
            "1.2.3-",
            "1.2.99999999999",
            " 1.2.3",
        ] {
            assert_eq!(Version::parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn only_the_tag_of_a_finished_version_counts() {
        assert_eq!(Version::of_tag("v0.2.0"), Version::parse("0.2.0"));
        for odd in [
            "0.2.0",
            "V0.2.0",
            "vv0.2.0",
            "v0.2.0-beta",
            "v0.2.0+1",
            "v00.2.0",
            "v0.2",
            "v0.2.0/../x",
            "nightly",
            "",
        ] {
            assert_eq!(Version::of_tag(odd), None, "{odd}");
        }
    }
}
