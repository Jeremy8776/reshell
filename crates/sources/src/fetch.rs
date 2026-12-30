//! Gets what is at an address, under the rules of the person: only from hosts that were allowed, also when one of them
//! sends us on to another.
//!
//! Invariants:
//! - Each step on the way goes to a host in `allowed`, or it is not made.
//! - Headers can have a key in them. They go to the first host and nowhere else, not even back again.
//! - A message never has the address, a header or a piece of the answer in it. Only who asks with a key to an account gets the
//!   answer of a server that says no, apart from the message, see [`Refusal`].
use crate::wire::{self, Most};
use reshell_address::{Host, Url};
use std::time::{Duration, Instant};
use windows::Win32::Networking::WinHttp::WinHttpTimeToSystemTime;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Time::SystemTimeToFileTime;
use windows::core::HSTRING;

/// Bytes of an answer.
pub const MOST: usize = 1 << 20;
/// For all steps together.
const LONGEST: Duration = Duration::from_secs(10);
const LONGEST_LARGE: Duration = Duration::from_secs(40);
/// Not named, because whoever sends us there has chosen the name.
const ELSEWHERE: &str = "It sends us on to another host, which is not under web in the permissions";
const MOST_STEPS: usize = 5;
/// Bytes of an answer with which a service does not let us in.
const MOST_NO: usize = 64 << 10;
/// No server can keep us away for longer.
const LONGEST_WAIT: Duration = Duration::from_secs(24 * 3600);

/// Why there is no answer, in a sentence for people.
#[derive(Debug, PartialEq)]
pub struct Trouble {
    pub why: String,
    /// The server said when to come back.
    pub wait: Option<Duration>,
    /// The number of its answer, when there was one.
    pub status: Option<u32>,
}

impl From<String> for Trouble {
    fn from(why: String) -> Trouble {
        Trouble { why, wait: None, status: None }
    }
}

/// The same, with what the server has said about it, when it does not let us in or was asked too often. It is not to be
/// trusted, and cannot be printed.
pub struct Refusal {
    pub trouble: Trouble,
    pub said: Vec<u8>,
}

impl From<String> for Refusal {
    fn from(why: String) -> Refusal {
        Refusal { trouble: why.into(), said: vec![] }
    }
}

pub fn fetch(url: &Url, headers: &[(String, String)], allowed: &[Host]) -> Result<Vec<u8>, Trouble> {
    fetch_by(url, headers, allowed, LONGEST, None)
}

/// The same for something that can be large, from this one host and no other.
pub fn fetch_large(url: &Url, most: usize) -> Result<Vec<u8>, Trouble> {
    let until = Instant::now() + LONGEST_LARGE;
    steps(url, &[], std::slice::from_ref(&url.host), Most { good: most, no: 0 }, until, None)
        .map_err(|r| elsewhere(r.trouble))
}

/// The same with a key to an account, which goes to this one host and no other.
pub fn fetch_signed(url: &Url, key: &str, most: usize, until: Instant) -> Result<Vec<u8>, Refusal> {
    let headers = [("Authorization".to_string(), format!("Bearer {key}"))];
    let until = until.min(Instant::now() + LONGEST_LARGE);
    let got =
        steps(url, &headers, std::slice::from_ref(&url.host), Most { good: most, no: MOST_NO }, until, None);
    got.map_err(|r| Refusal { trouble: elsewhere(r.trouble), ..r })
}

fn elsewhere(t: Trouble) -> Trouble {
    if t.why == ELSEWHERE { "It sends us on to another host".to_string().into() } else { t }
}

/// Send a form to exactly this address, and get the number and the text of the answer, also when it says no.
pub fn send(url: &Url, form: &str) -> Result<(u32, Vec<u8>), Trouble> {
    let headers = [("Accept".to_string(), "application/json".to_string())];
    let r =
        wire::ask(url, &headers, Some(form), Most { good: MOST, no: MOST }, Instant::now() + LONGEST, None)?;
    if r.status == 429 || r.status >= 500 {
        let why = format!("{} has no answer ({})", url.host, r.status);
        return Err(Trouble { why, wait: r.retry.as_deref().and_then(wait), status: Some(r.status) });
    }
    Ok((r.status, r.body))
}

fn fetch_by(
    url: &Url,
    headers: &[(String, String)],
    allowed: &[Host],
    longest: Duration,
    resolve: Option<&str>,
) -> Result<Vec<u8>, Trouble> {
    steps(url, headers, allowed, Most { good: MOST, no: 0 }, Instant::now() + longest, resolve)
        .map_err(|r| r.trouble)
}

fn steps(
    url: &Url,
    headers: &[(String, String)],
    allowed: &[Host],
    most: Most,
    until: Instant,
    resolve: Option<&str>,
) -> Result<Vec<u8>, Refusal> {
    let (mut url, mut headers) = (url.clone(), headers);
    for _ in 0..MOST_STEPS {
        if !allowed.contains(&url.host) {
            return Err(ELSEWHERE.to_string().into());
        }
        let r = wire::ask(&url, headers, None, most, until, resolve)?;
        match (r.status, &r.location) {
            (200..=299, _) => return Ok(r.body),
            (301 | 302 | 303 | 307 | 308, Some(to)) => {
                let next = url.join(to).map_err(|_| format!("{} sends us on to nowhere", url.host))?;
                if next.host != url.host {
                    headers = &[];
                }
                url = next;
            }
            (s, _) => {
                let why = match s {
                    401 | 403 => format!("{} does not let us in ({s})", url.host),
                    404 | 410 => format!("{} has nothing at this address ({s})", url.host),
                    429 => format!("{} was asked too often ({s})", url.host),
                    s => format!("{} has no answer ({s})", url.host),
                };
                let wait = r.retry.as_deref().and_then(wait);
                return Err(Refusal { trouble: Trouble { why, wait, status: Some(s) }, said: r.body });
            }
        }
    }
    Err(format!("{} sends us round in circles", url.host).into())
}

/// How long a server wants us to stay away: seconds, or a date.
fn wait(said: &str) -> Option<Duration> {
    let said = said.trim();
    if let Ok(s) = said.parse::<u64>() {
        return Some(Duration::from_secs(s).min(LONGEST_WAIT));
    }
    let mut date = Default::default();
    let mut then = Default::default();
    // SAFETY: plain functions with room for what they write.
    let now = unsafe {
        WinHttpTimeToSystemTime(&HSTRING::from(said), &mut date).ok()?;
        SystemTimeToFileTime(&date, &mut then).ok()?;
        GetSystemTimeAsFileTime()
    };
    let ticks =
        |f: windows::Win32::Foundation::FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some(Duration::from_micros(ticks(then).saturating_sub(ticks(now)) / 10).min(LONGEST_WAIT))
}

/// Something to ask, for the tests here and in `web`.
#[cfg(test)]
#[path = "test_server.rs"]
pub mod server;

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
