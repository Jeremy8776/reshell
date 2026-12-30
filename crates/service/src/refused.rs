//! What a service says when it does not let us in, and what may be made of it. Where the reason, the sentence and the link
//! stand, and what a reason means, is in its description.
//!
//! Invariants:
//! - What a server says is not to be trusted. Its sentence comes out short, on one line, and without anything that looks like
//!   an address or a key. Of its links only those with https to a host that the description names come out.
//! - The hosts of the links get no key. They are not among [`crate::Service::hosts`], and are only opened in the browser.
use crate::Path;
use crate::read::Look;
use reshell_address::{Host, Url};

/// Letters of a sentence of the service.
const LONGEST: usize = 200;
/// Letters of a word. Keys and names of accounts are longer, and hardly any word is.
const LONGEST_WORD: usize = 24;
/// As many digits as the number of an account or a project has at least.
const MOST_DIGITS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Means {
    /// Something has to be switched on at the service. Another sign-in does not help.
    Off,
    /// The person or the service has not allowed it.
    Permission,
    /// It was asked too often, and answers again later.
    Often,
}

impl Means {
    const ALL: [(&str, Means); 3] =
        [("off", Means::Off), ("permission", Means::Permission), ("often", Means::Often)];
}

/// Where each thing stands in an answer that says no. The first place that has something counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refused {
    pub reason: Vec<Path>,
    pub says: Vec<Path>,
    pub link: Vec<Path>,
    /// A link may lead to these and nowhere else.
    pub hosts: Vec<Host>,
    pub known: Vec<Known>,
}

/// Reasons that mean the same, and what to tell the person.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub reasons: Vec<String>,
    pub means: Means,
    pub why: String,
}

impl Refused {
    pub(crate) fn read(t: &Look) -> Result<Refused, String> {
        let paths = |n| -> Result<Vec<Path>, String> {
            Ok(t.texts(n)?.iter().map(|p| p.split('.').map(String::from).collect()).collect())
        };
        let hosts = t.texts("hosts")?.into_iter().map(|h| match Host::parse(&h) {
            Ok(h) if !h.home() => Ok(h),
            Ok(_) => t.wrong("hosts", "can only have hosts on the internet"),
            Err(e) => t.wrong("hosts", &format!("has a mistake: {e}")),
        });
        let hosts = hosts.collect::<Result<Vec<_>, _>>()?;
        let known = t.tables("known")?.into_iter().map(|k| {
            let k = Look::new(k, " in [[refused.known]]");
            let (reasons, means, why) = (k.texts("reasons")?, k.text("means")?, k.text("why")?);
            let Some(means) = Means::ALL.iter().find(|m| m.0 == means) else {
                return k.wrong("means", "is \"off\", \"permission\" or \"often\"");
            };
            k.end()?;
            Ok(Known { reasons, means: means.1, why })
        });
        let known = known.collect::<Result<Vec<_>, _>>()?;
        let out =
            Refused { reason: paths("reason")?, says: paths("says")?, link: paths("link")?, hosts, known };
        if !out.known.is_empty() && out.reason.is_empty() {
            return t.wrong("reason", "is missing, so nothing in known can be found");
        }
        if !out.link.is_empty() && out.hosts.is_empty() {
            return t.wrong("hosts", "is missing. It says where a link may lead");
        }
        t.end()?;
        Ok(out)
    }

    /// The first that knows one of the reasons in the answer.
    pub fn known(&self, reasons: &[String]) -> Option<&Known> {
        self.known.iter().find(|k| k.reasons.iter().any(|r| reasons.contains(r)))
    }

    /// The first of these links that may be opened.
    pub fn link(&self, given: &[String]) -> Option<Url> {
        given.iter().filter_map(|l| Url::parse(l).ok()).find(|u| u.https && self.hosts.contains(&u.host))
    }
}

/// A sentence of the service as it may be shown. `None`: there is nothing left of it.
/// `secret`: when one of these is in it, it is not shown at all.
pub fn plain(said: &str, secret: &[&str]) -> Option<String> {
    if secret.iter().any(|s| !s.is_empty() && said.contains(s)) {
        return None;
    }
    // Letters that cannot be seen, or that turn the direction of writing, are neither of these.
    let good = |c: char| c.is_alphanumeric() || c.is_ascii_punctuation() || "’‘“”–…".contains(c);
    let clean: String = said.chars().take(LONGEST * 20).map(|c| if good(c) { c } else { ' ' }).collect();
    let shown = |w: &&str| {
        let digits = w.chars().filter(|c| c.is_ascii_digit()).count();
        w.chars().count() <= LONGEST_WORD && digits <= MOST_DIGITS && !w.contains(['@', '/', '\\'])
    };
    let mut out = String::new();
    let mut words = clean.split_whitespace().map(|w| if shown(&w) { w } else { "…" }).peekable();
    if !words.clone().any(|w| w.chars().any(char::is_alphanumeric)) {
        return None;
    }
    while let Some(w) = words.next() {
        if out.chars().count() + w.chars().count() >= LONGEST {
            out.push('…');
            break;
        }
        // Several that are left out side by side are one gap.
        if w == "…" && words.peek() == Some(&"…") {
            continue;
        }
        out.push_str(w);
        out.push(' ');
    }
    Some(out.trim_end().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OURS, Service};

    fn google() -> Refused {
        Service::parse("google", OURS[0].1).unwrap().refused
    }
    fn texts(all: &[&str]) -> Vec<String> {
        all.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn google_says_three_things_that_we_know() {
        let g = google();
        for (reason, means) in [
            ("accessNotConfigured", Means::Off),
            ("SERVICE_DISABLED", Means::Off),
            ("insufficientPermissions", Means::Permission),
            ("ACCESS_TOKEN_SCOPE_INSUFFICIENT", Means::Permission),
            ("rateLimitExceeded", Means::Often),
            ("userRateLimitExceeded", Means::Often),
            ("quotaExceeded", Means::Often),
        ] {
            assert_eq!(g.known(&texts(&["other", reason])).unwrap().means, means, "{reason}");
        }
        assert!(g.known(&texts(&["forbidden"])).is_none() && g.known(&[]).is_none());
    }

    #[test]
    fn a_link_leads_only_to_a_host_that_is_named() {
        let g = google();
        let good = "https://console.developers.google.com/apis/api/tasks.googleapis.com/overview?project=1";
        for bad in [
            "http://console.developers.google.com/",
            "https://console.developers.google.com:8443/",
            "https://console.developers.google.com.evil.example.org/",
            "https://console.developers.google.com@evil.example.org/",
            "https://evil.example.org/?console.developers.google.com",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "",
        ] {
            assert!(g.link(&texts(&[bad])).is_none(), "{bad}");
            assert_eq!(g.link(&texts(&[bad, good])).unwrap().whole(), good);
        }
        assert!(Refused::default().link(&texts(&[good])).is_none());
    }

    #[test]
    fn a_sentence_of_the_service_is_short_and_plain() {
        assert_eq!(plain(" Not \n allowed\u{202e} here. ", &[]).unwrap(), "Not allowed here.");
        let long = "Google Calendar API has not been used in project 123456789012 before. See https://example.org/?key=1 now";
        let want = "Google Calendar API has not been used in project … before. See … now";
        assert_eq!(plain(long, &[]).unwrap(), want);
        assert_eq!(plain("No me@example.org C:\\x here", &[]).unwrap(), "No … here");
        assert_eq!(plain("The key abc is old", &["", "abc"]), None);
        for nothing in ["", " \u{200b} ", "https://example.org/a", "..."] {
            assert_eq!(plain(nothing, &[]), None, "{nothing}");
        }
        let much = plain(&"word ".repeat(100_000), &[]).unwrap();
        assert!(much.chars().count() <= LONGEST + 1 && much.ends_with('…'));
        assert_eq!(plain(&"x".repeat(100_000), &[]), None);
    }
}
