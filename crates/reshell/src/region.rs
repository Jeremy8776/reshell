//! What Windows says about the person and this computer, and seldom says anew: how days and months are called, which day a week
//! begins with, the two names, and how long Windows is up.
//!
//! Invariants:
//! - The language is the one of the dates in Windows, "Regional format" in its settings, so a skin and Windows' own clock agree.
//! - Whatever Windows does not know is English, and nothing is ever half in one language and half in another.
use crate::app::App;
use reshell_skin::{DayNames, Identity, Skin};
use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::WindowsProgramming::{GetComputerNameW, GetUserNameW};
use windows::core::{HSTRING, PCWSTR, PWSTR};

/// Beside the number of a day. Languages without such a form give the usual one.
const BESIDE: u32 = LOCALE_RETURN_GENITIVE_NAMES;

fn text(b: &[u16]) -> Option<String> {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    (end > 0).then(|| String::from_utf16_lossy(&b[..end]))
}

fn say(locale: &HSTRING, what: u32) -> Option<String> {
    let mut b = [0u16; 128];
    let n = unsafe { GetLocaleInfoEx(locale, what, Some(&mut b)) };
    // With the zero at the end.
    text(b.get(..usize::try_from(n).ok()?)?)
}

fn number(locale: PCWSTR, what: u32) -> Option<u16> {
    // A number of 32 bits, in the place of two letters.
    let mut b = [0u16; 2];
    (unsafe { GetLocaleInfoEx(locale, what | LOCALE_RETURN_NUMBER, Some(&mut b)) } > 0).then_some(b[0])
}

/// Windows takes any name that is well formed and makes something up for it. So a place that it does not know is left out, and a
/// language that it does not know is `None`.
fn known(locale: &str) -> Option<HSTRING> {
    let there = |l: &str| {
        let name = HSTRING::from(l);
        let valid = !l.is_empty() && unsafe { IsValidLocaleName(&name) }.as_bool();
        (valid && number(PCWSTR(name.as_ptr()), LOCALE_ICONSTRUCTEDLOCALE) == Some(0)).then_some(name)
    };
    there(locale).or_else(|| there(locale.split('-').next()?))
}

/// So many names that stand one after the other in Windows' own list.
fn row<const N: usize>(locale: &HSTRING, first: u32, how: u32) -> Option<[String; N]> {
    let all: Option<Vec<String>> = (0..N as u32).map(|i| say(locale, (first + i) | how)).collect();
    all?.try_into().ok()
}

/// `None`: it is English, or something is missing. Windows has forms of its own for that, such as "Sept", and skins
/// were made with ours.
fn read(name: &HSTRING) -> Option<DayNames> {
    if say(name, LOCALE_SISO639LANGNAME)? == "en" {
        return None;
    }
    // Windows counts from Monday.
    let from_sunday = |mut all: [String; 7]| {
        all.rotate_right(1);
        all
    };
    Some(DayNames {
        days: from_sunday(row(name, LOCALE_SDAYNAME1, 0)?),
        short_days: from_sunday(row(name, LOCALE_SABBREVDAYNAME1, 0)?),
        months: row(name, LOCALE_SMONTHNAME1, 0)?,
        short_months: row(name, LOCALE_SABBREVMONTHNAME1, 0)?,
        months_of: row(name, LOCALE_SMONTHNAME1, BESIDE)?,
        short_months_of: row(name, LOCALE_SABBREVMONTHNAME1, BESIDE)?,
    })
}

/// The names in the language with this short name. Each is read once and kept: Windows has a few hundred, and only those that
/// skins ask for.
fn names(locale: &str) -> &'static DayNames {
    static KNOWN: LazyLock<Mutex<BTreeMap<String, &'static DayNames>>> = LazyLock::new(Default::default);
    let Some(name) = known(locale) else { return DayNames::english() };
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = all.get(&name.to_string()) {
        return n;
    }
    let Some(new) = read(&name) else { return DayNames::english() };
    let new: &'static DayNames = Box::leak(Box::new(new));
    all.insert(name.to_string(), new);
    new
}

/// Those of the person.
pub fn own() -> &'static DayNames {
    // The longest name that Windows has, with the zero.
    let mut b = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut b) };
    text(&b[..n.max(0) as usize]).map_or(DayNames::english(), |l| names(&l))
}

/// Those that this skin wants. `own`: those of the person, for one that does not say.
pub fn of(skin: &Skin, own: &'static DayNames) -> &'static DayNames {
    skin.language.as_ref().map_or(own, |l| names(l))
}

/// The day that a week begins with. 0 is Sunday, as in a skin.
pub fn week_first() -> Option<u16> {
    // Windows counts from Monday.
    number(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK).filter(|d| *d < 7).map(|d| (d + 1) % 7)
}

fn identity() -> Option<Identity> {
    let (mut computer, mut user) = ([0u16; 256], [0u16; 257]);
    let (mut long, mut wide) = (computer.len() as u32, user.len() as u32);
    unsafe {
        GetComputerNameW(Some(PWSTR(computer.as_mut_ptr())), &mut long).ok()?;
        GetUserNameW(Some(PWSTR(user.as_mut_ptr())), &mut wide).ok()?;
    }
    Some(Identity { computer: text(&computer)?, user: text(&user)? })
}

/// In whole minutes. Time asleep counts, as in the Task Manager.
pub fn uptime() -> u32 {
    (unsafe { GetTickCount64() } / 60_000) as u32
}

impl App {
    /// The person may have chosen another region.
    pub fn look_at_region(&mut self) {
        let (names, first) = (own(), week_first());
        if !std::ptr::eq(names, self.names) || first != self.data.week_first {
            (self.names, self.data.week_first) = (names, first);
            self.look_again(|_| true);
        }
    }

    pub fn learn_identity(&mut self) {
        if self.data.identity.is_none() {
            self.data.identity = identity();
            self.look_again(|n| n.identity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_months_come_in_other_languages() {
        // Windows knows these without a language pack.
        let german = names("de-DE");
        assert_eq!((&german.days[0][..], &german.days[1][..]), ("Sonntag", "Montag"));
        assert_eq!((&german.months[2][..], &german.short_days[3][..]), ("März", "Mi"));
        let polish = names("pl-PL");
        assert_eq!((&polish.months[0][..], &polish.months_of[0][..]), ("styczeń", "stycznia"));
        assert!(std::ptr::eq(names("de-DE"), german), "read once");
    }

    #[test]
    fn english_is_ours_and_stands_in_for_what_nobody_knows() {
        for l in ["en", "en-GB", "en-US", "zz", "qq-QQ", ""] {
            assert!(std::ptr::eq(names(l), DayNames::english()), "{l}");
        }
        let skin = |s: &str| reshell_skin::parse(s).unwrap();
        let german = names("de");
        assert!(std::ptr::eq(names("de-ZZ"), german), "a place that nobody knows");
        assert_eq!(german.days[0], "Sonntag");
        assert!(std::ptr::eq(of(&skin(""), german), german));
        assert!(std::ptr::eq(of(&skin("language='en'"), german), DayNames::english()));
    }

    #[test]
    fn windows_says_who_where_and_how_long() {
        assert!(week_first().is_some_and(|d| d < 7));
        let i = identity().unwrap();
        assert!(!i.computer.is_empty() && !i.user.is_empty() && !i.user.contains('\0'));
        assert!(uptime() < 60 * 24 * 365 * 10);
    }
}
