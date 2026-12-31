//! Clock formats such as `HH:mm` and `ddd d MMM`, and when the next change is due.
use crate::day_names::DayNames;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    /// 1 to 12.
    pub month: u16,
    pub day: u16,
    /// 0 is Sunday.
    pub weekday: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millisecond: u16,
}

/// How often a clock changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockStep {
    Minute,
    Second,
}

/// Milliseconds until the shown time is out of date.
pub fn until_next(now: &LocalTime, step: ClockStep) -> u32 {
    let ms = 1000 - (now.millisecond as u32).min(999);
    match step {
        ClockStep::Second => ms,
        ClockStep::Minute => (59 - (now.second as u32).min(59)) * 1000 + ms,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Code(char, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimeFormat(Vec<Piece>);

impl TimeFormat {
    pub fn parse(s: &str) -> Result<TimeFormat, String> {
        let mut out: Vec<Piece> = vec![];
        let mut text = String::new();
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\'' {
                loop {
                    match it.next() {
                        Some('\'') => break,
                        Some(c) => text.push(c),
                        None => return Err("a quoted word in a time format is missing its closing '".into()),
                    }
                }
                continue;
            }
            if !c.is_ascii_alphabetic() {
                text.push(c);
                continue;
            }
            let mut n = 1;
            while it.next_if_eq(&c).is_some() {
                n += 1;
            }
            let most = match c {
                'H' | 'h' | 'm' | 's' | 't' => 2,
                'd' | 'M' | 'y' => 4,
                _ => 0,
            };
            if n > most || (c == 't' && n != 2) || (c == 'y' && n != 2 && n != 4) {
                let run: String = std::iter::repeat_n(c, n).collect();
                return Err(format!(
                    "`{run}` is not a time code. Use HH, H, hh, h, mm, m, ss, s, tt, dddd, ddd, dd, d, \
                     MMMM, MMM, MM, M, yyyy or yy, and put words in 'single quotes'"
                ));
            }
            if !text.is_empty() {
                out.push(Piece::Text(std::mem::take(&mut text)));
            }
            out.push(Piece::Code(c, n));
        }
        if !text.is_empty() {
            out.push(Piece::Text(text));
        }
        if !out.iter().any(|p| matches!(p, Piece::Code(..))) {
            return Err("a time format needs at least one code, such as HH:mm".into());
        }
        Ok(TimeFormat(out))
    }

    pub fn step(&self) -> ClockStep {
        if self.0.iter().any(|p| matches!(p, Piece::Code('s', _))) {
            ClockStep::Second
        } else {
            ClockStep::Minute
        }
    }

    pub fn show(&self, t: &LocalTime, names: &DayNames, out: &mut String) {
        let beside = self.0.iter().any(|p| matches!(p, Piece::Code('d', 1 | 2)));
        for p in &self.0 {
            let (c, n) = match p {
                Piece::Text(s) => {
                    out.push_str(s);
                    continue;
                }
                Piece::Code(c, n) => (*c, *n),
            };
            let num = |v: u16| if n >= 2 { format!("{v:02}") } else { v.to_string() };
            out.push_str(&match (c, n) {
                ('H', _) => num(t.hour),
                ('h', _) => num(if t.hour.is_multiple_of(12) { 12 } else { t.hour % 12 }),
                ('m', _) => num(t.minute),
                ('s', _) => num(t.second),
                ('t', _) => if t.hour < 12 { "AM" } else { "PM" }.into(),
                ('d', 3 | 4) => names.day(t.weekday, n == 3).into(),
                ('d', _) => num(t.day),
                ('M', 3 | 4) => names.month(t.month, n == 3, beside).into(),
                ('M', _) => num(t.month),
                ('y', 2) => format!("{:02}", t.year % 100),
                _ => t.year.to_string(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: LocalTime = LocalTime {
        year: 2026,
        month: 12,
        day: 6,
        weekday: 0,
        hour: 15,
        minute: 4,
        second: 9,
        millisecond: 250,
    };
    fn show(f: &str, t: &LocalTime) -> String {
        show_in(f, t, DayNames::english())
    }
    fn show_in(f: &str, t: &LocalTime, names: &DayNames) -> String {
        let mut s = String::new();
        TimeFormat::parse(f).unwrap().show(t, names, &mut s);
        s
    }

    #[test]
    fn a_month_has_another_form_beside_the_number_of_a_day() {
        let mut polish = DayNames::english().clone();
        polish.months[11] = "grudzień".into();
        polish.months_of[11] = "grudnia".into();
        polish.days[0] = "niedziela".into();
        assert_eq!(show_in("dddd d MMMM", &T, &polish), "niedziela 6 grudnia");
        assert_eq!(show_in("MMMM yyyy", &T, &polish), "grudzień 2026");
        assert_eq!(show_in("dddd MMMM", &T, &polish), "niedziela grudzień", "a weekday is no number");
    }

    #[test]
    fn every_code() {
        assert_eq!(show("HH:mm:ss", &T), "15:04:09");
        assert_eq!(show("H.m.s h hh tt", &T), "15.4.9 3 03 PM");
        assert_eq!(show("dddd ddd dd d", &T), "Sunday Sun 06 6");
        assert_eq!(show("MMMM MMM MM M yyyy yy", &T), "December Dec 12 12 2026 26");
        assert_eq!(show("'at' HH 'o''clock'", &T), "at 15 oclock");
    }

    #[test]
    fn midnight_and_noon_on_a_twelve_hour_clock() {
        assert_eq!(show("h tt", &LocalTime { hour: 0, ..T }), "12 AM");
        assert_eq!(show("h tt", &LocalTime { hour: 12, ..T }), "12 PM");
    }

    #[test]
    fn mistakes_are_named() {
        assert!(TimeFormat::parse("HHH").unwrap_err().contains("`HHH`"));
        assert!(TimeFormat::parse("HH at").unwrap_err().contains("`a`"));
        assert!(TimeFormat::parse("'open").unwrap_err().contains("closing"));
        assert!(TimeFormat::parse("--").is_err() && TimeFormat::parse("").is_err());
    }

    #[test]
    fn waits_exactly_until_the_next_change() {
        assert_eq!(until_next(&T, ClockStep::Second), 750);
        assert_eq!(until_next(&T, ClockStep::Minute), 50_750);
        assert_eq!(TimeFormat::parse("HH:mm").unwrap().step(), ClockStep::Minute);
        assert_eq!(TimeFormat::parse("mm:ss").unwrap().step(), ClockStep::Second);
    }
}
