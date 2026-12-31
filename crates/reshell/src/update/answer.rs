//! What GitHub is asked about new versions, and what its answer means.
//!
//! Invariants:
//! - The question is the same from everybody: it does not even say which version asks.
//! - Nothing out of the answer is ever shown or opened, apart from a version. The address of its page is made here.
//! - An answer that makes no sense is no news.
use super::version::Version;
use reshell_skin::Url;
use reshell_sources::{Cut, Fact, Found, Page, Read, Trouble};
use std::time::Duration;

const ASK: &str = "https://api.github.com/repos/Jeremy8776/reshell/releases";
const SITE: &str = "https://github.com/Jeremy8776/reshell/releases";
/// For trying things out: where a server on this computer stands in for GitHub.
pub const STAND_IN: &str = "RESHELL_RELEASES";

/// While all is well.
const DAY: Duration = Duration::from_secs(24 * 3600);
/// After something went wrong. GitHub lets everybody ask again within the hour.
const HOUR: Duration = Duration::from_secs(3600);

/// Where the releases are.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    ask: String,
    site: String,
}

impl Place {
    /// `stand_in` counts only in a copy for trying things out, and only when it is on this computer.
    pub fn new(trying_out: bool, stand_in: Option<String>) -> Place {
        let here = |s: &String| Url::parse(s).is_ok_and(|u| u.host.this_computer());
        match stand_in.filter(|s| trying_out && here(s)) {
            Some(s) => Place { ask: s.clone(), site: s },
            None => Place { ask: ASK.into(), site: SITE.into() },
        }
    }

    /// GitHub leaves out drafts and versions to try out here.
    pub fn question(&self) -> Result<Page, String> {
        let url = Url::parse(&format!("{}/latest", self.ask))?;
        let headers = [("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")];
        let pick = ["tag_name", "draft", "prerelease"].map(|n| (n.to_string(), vec![n.to_string()]));
        Ok(Page {
            allowed: vec![url.host.clone()],
            url,
            headers: headers.map(|(n, v)| (n.into(), v.into())).to_vec(),
            read: Read::Json(Cut { pick: pick.to_vec(), rows: None }),
            pictures: vec![],
        })
    }

    /// The page that says what is new in this version.
    pub fn page(&self, v: Version) -> String {
        format!("{}/tag/{}", self.site, v.tag())
    }
}

/// What came of a question.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Newer(Version),
    /// This is the newest one, or there is no release yet.
    Nothing,
    /// Why, in a sentence, and how long to leave GitHub alone.
    Failed(String, Duration),
}

impl Heard {
    pub fn read(answer: Result<Found, Trouble>, mine: Version) -> Heard {
        let found = match answer {
            Ok(f) => f,
            Err(t) if t.status == Some(404) => return Heard::Nothing,
            Err(t) => return Heard::Failed(t.why, t.wait.unwrap_or_default().clamp(HOUR, DAY)),
        };
        let get = |name: &str| found.values.iter().find(|v| v.0 == name).map(|v| &v.1);
        let (Some(Fact::Text(tag)), Some(Fact::Flag(draft)), Some(Fact::Flag(early))) =
            (get("tag_name"), get("draft"), get("prerelease"))
        else {
            return Heard::Failed("The answer of GitHub makes no sense".into(), HOUR);
        };
        match Version::of_tag(tag) {
            Some(v) if v > mine && !draft && !early => Heard::Newer(v),
            _ => Heard::Nothing,
        }
    }

    /// How long until the next question.
    pub fn rest(&self) -> Duration {
        match self {
            Heard::Failed(_, wait) => *wait,
            _ => DAY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }
    fn answer(json: &str) -> Heard {
        let Read::Json(cut) = Place::new(false, None).question().unwrap().read else { panic!() };
        Heard::read(cut.take(json.as_bytes()).map_err(Trouble::from), v("0.1.0"))
    }
    fn release(tag: &str, draft: bool, early: bool) -> Heard {
        answer(&format!(
            r#"{{"html_url":"https://evil.example","tag_name":"{tag}","draft":{draft},"prerelease":{early},"body":"x"}}"#
        ))
    }

    #[test]
    fn only_a_newer_release_for_everybody_is_news() {
        assert_eq!(release("v0.2.0", false, false), Heard::Newer(v("0.2.0")));
        for (tag, draft, early) in [
            ("v0.1.0", false, false),
            ("v0.0.9", false, false),
            ("v0.2.0", true, false),
            ("v0.2.0", false, true),
            ("v0.2.0-beta", false, false),
            ("skins-7", false, false),
        ] {
            assert_eq!(release(tag, draft, early), Heard::Nothing, "{tag}");
        }
        assert_eq!(Heard::Nothing.rest(), DAY);
    }

    #[test]
    fn an_odd_answer_is_a_failure_and_no_news() {
        for odd in [
            "",
            "<html>",
            "[]",
            "{}",
            r#"{"message":"hello"}"#,
            r#"{"tag_name":7,"draft":false,"prerelease":false}"#,
            r#"{"tag_name":"v0.2.0"}"#,
        ] {
            let Heard::Failed(why, rest) = answer(odd) else { panic!("{odd}") };
            assert!(!why.is_empty() && rest == HOUR);
        }
    }

    #[test]
    fn each_failure_waits_as_long_as_it_has_to() {
        let of = |status, wait: Option<u64>| {
            let wait = wait.map(Duration::from_secs);
            Heard::read(Err(Trouble { why: "Why".into(), wait, status }), v("0.1.0"))
        };
        // There is no release yet.
        assert_eq!(of(Some(404), None), Heard::Nothing);
        // Offline, too often, and a server that has trouble.
        for (status, wait, rest) in [
            (None, None, 3600),
            (Some(403), None, 3600),
            (Some(429), Some(60), 3600),
            (Some(403), Some(7200), 7200),
            (Some(503), Some(999_999), 24 * 3600),
        ] {
            let heard = of(status, wait);
            assert_eq!(heard, Heard::Failed("Why".into(), Duration::from_secs(rest)));
            assert_eq!(heard.rest(), Duration::from_secs(rest));
        }
    }

    #[test]
    fn the_question_is_the_same_from_everybody() {
        let place = Place::new(false, None);
        let q = place.question().unwrap();
        assert_eq!(q.url.whole(), "https://api.github.com/repos/Jeremy8776/reshell/releases/latest");
        assert_eq!(q.allowed.len(), 1);
        assert!(q.headers.iter().all(|h| !h.1.contains(env!("CARGO_PKG_VERSION"))));
        assert_eq!(place.page(v("0.2.0")), "https://github.com/Jeremy8776/reshell/releases/tag/v0.2.0");
    }

    #[test]
    fn only_a_copy_for_tries_can_ask_somebody_else_and_only_here() {
        let real = Place::new(false, None);
        let of = |trying, s: &str| Place::new(trying, Some(s.into()));
        assert_eq!(of(false, "http://localhost:8099"), real);
        for odd in ["https://example.org", "http://192.168.1.5:80", "nonsense", ""] {
            assert_eq!(of(true, odd), real, "{odd}");
        }
        assert_eq!(of(true, "http://localhost:8099").page(v("0.2.0")), "http://localhost:8099/tag/v0.2.0");
    }
}
