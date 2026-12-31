//! How the days and months are called in one language, for `{time:dddd}` and dates in text. This crate knows English. Any other
//! language is handed in from outside, in [`World::names`](crate::World), so that a test and a picture say the same everywhere.
use std::sync::LazyLock;

/// Sunday and January come first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayNames {
    pub days: [String; 7],
    pub short_days: [String; 7],
    pub months: [String; 12],
    pub short_months: [String; 12],
    /// The same beside the number of a day. Some languages have another form then, such as Polish "5 stycznia".
    pub months_of: [String; 12],
    pub short_months_of: [String; 12],
}

static ENGLISH: LazyLock<DayNames> = LazyLock::new(|| {
    let days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let short = |n: &str| n[..3].to_string();
    DayNames {
        days: days.map(String::from),
        short_days: days.map(short),
        months: months.map(String::from),
        short_months: months.map(short),
        months_of: months.map(String::from),
        short_months_of: months.map(short),
    }
});

impl DayNames {
    pub fn english() -> &'static DayNames {
        &ENGLISH
    }
    /// 0 is Sunday.
    pub(crate) fn day(&self, weekday: u16, short: bool) -> &str {
        let all = if short { &self.short_days } else { &self.days };
        &all[weekday as usize % 7]
    }
    /// 1 to 12. `beside`: the number of a day stands in the same date.
    pub(crate) fn month(&self, month: u16, short: bool, beside: bool) -> &str {
        let all = match (short, beside) {
            (false, false) => &self.months,
            (false, true) => &self.months_of,
            (true, false) => &self.short_months,
            (true, true) => &self.short_months_of,
        };
        &all[(month.max(1) as usize - 1) % 12]
    }
}

/// Whether this can be the name of a language, such as "en", "pt-BR" or "zh-Hant-TW". Whether Windows knows it is seen later.
pub(crate) fn language(tag: &str) -> Result<(), String> {
    let mut parts = tag.split('-');
    let first = parts.next().unwrap_or("");
    let main = (2..=3).contains(&first.len()) && first.bytes().all(|b| b.is_ascii_alphabetic());
    let more = |p: &str| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric());
    if main && tag.len() <= 35 && parts.all(more) {
        return Ok(());
    }
    Err(format!("\"{tag}\" is not the short name of a language, such as \"en\", \"de\" or \"pt-BR\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_has_a_short_name() {
        for good in ["en", "de", "fil", "pt-BR", "zh-Hant-TW", "ca-ES-valencia"] {
            assert_eq!(language(good), Ok(()), "{good}");
        }
        for bad in ["", "e", "English", "de_DE", "de-", "-de", "1n", "en GB", "en-\u{202e}GB"] {
            assert!(language(bad).is_err(), "{bad}");
        }
    }
}
