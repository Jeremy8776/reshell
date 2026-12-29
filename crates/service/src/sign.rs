//! What is said to a service while somebody signs in: the page in the browser, what comes back from it, and the forms with
//! which a key is asked for, renewed and given back. This is OAuth 2.0 for programs on a computer (RFC 8252 and 7636).
//!
//! Invariants:
//! - A code from the browser counts only with the very `state` that this sign-in has sent out.
//! - Nothing with a secret in it can be printed, and no message has any of it, also not what a service has written.
use crate::Service;
use reshell_address::{Url, escaped};
use std::fmt;

/// The program, as the service knows it. The person has made it there.
#[derive(Clone, PartialEq)]
pub struct Client {
    pub id: String,
    pub secret: Option<String>,
}

/// What the service gives for a code or for an old key.
#[derive(Clone, PartialEq)]
pub struct Grant {
    /// For questions, and only for a while.
    pub access: String,
    pub seconds: u64,
    /// For the next one of these. It is the secret that is kept.
    pub renew: Option<String>,
    /// What the person has said yes to, when the service says it.
    pub scopes: Option<Vec<String>>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a client")
    }
}
impl fmt::Debug for Grant {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a key")
    }
}

/// What the browser has brought back.
#[derive(PartialEq)]
pub enum Returned {
    Code(String),
    /// In a sentence for people.
    No(String),
    /// Somebody else, or an old page. It counts as if nobody had come.
    NotOurs,
}

/// Why there is no key.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub why: String,
    /// Only a new sign-in helps.
    pub ended: bool,
}

/// The page on which the person says yes. `back`: this computer, with the port at which somebody listens.
pub fn permission(s: &Service, id: &str, back: &str, state: &str, challenge: &str) -> Result<Url, String> {
    let scopes = s.scopes().join(" ");
    let ours = [
        ("client_id", id),
        ("redirect_uri", back),
        ("response_type", "code"),
        ("scope", &scopes),
        ("state", state),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
    ];
    // What we say ourselves cannot be said in another way by the description.
    let extra = s.sign_in.extra.iter().map(|(n, v)| (&n[..], &v[..]));
    let extra = extra.filter(|(n, _)| ours.iter().all(|o| o.0 != *n));
    let all = form(ours.iter().copied().chain(extra));
    let allow = s.sign_in.allow.whole();
    Url::parse(&format!("{allow}{}{all}", if allow.contains('?') { '&' } else { '?' }))
}

/// `path`: what the browser has asked for, from the first `/` on. `at`: the path that was sent out.
pub fn returned(path: &str, at: &str, state: &str) -> Returned {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let get = |n: &str| {
        let mut all = query.split('&').filter_map(|p| p.split_once('=')).filter(|p| p.0 == n);
        // One that is there twice is no honest one.
        let first = all.next().and_then(|p| plain(p.1));
        first.filter(|_| all.next().is_none())
    };
    if path.trim_end_matches('/') != at.trim_end_matches('/') || get("state").as_deref() != Some(state) {
        return Returned::NotOurs;
    }
    match (get("code"), get("error").as_deref()) {
        (_, Some("access_denied")) => {
            Returned::No("Nothing was connected, because it was not allowed".into())
        }
        (_, Some(_)) => Returned::No("The service has refused the sign-in".into()),
        (Some(code), None) if !code.is_empty() => Returned::Code(code),
        _ => Returned::No("The service has sent the browser back without an answer".into()),
    }
}

/// Of a piece of an address.
fn plain(s: &str) -> Option<String> {
    let (mut out, mut rest) = (vec![], s.bytes());
    while let Some(b) = rest.next() {
        out.push(match b {
            b'+' => b' ',
            b'%' => {
                let two = [rest.next()?, rest.next()?];
                let two = std::str::from_utf8(&two).ok().filter(|t| !t.starts_with('+'))?;
                u8::from_str_radix(two, 16).ok()?
            }
            b => b,
        });
    }
    String::from_utf8(out).ok()
}

fn form<'a>(all: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    all.map(|(n, v)| format!("{}={}", escaped(n), escaped(v))).collect::<Vec<_>>().join("&")
}

/// The name and the secret of the client come last, and the secret only where the service wants one.
fn with_client(s: &Service, c: &Client, all: &[(&str, &str)]) -> String {
    let secret = c.secret.as_deref().filter(|_| s.sign_in.secret).map(|t| ("client_secret", t));
    form(all.iter().copied().chain([("client_id", &c.id[..])]).chain(secret))
}

/// The form that turns a code into a key.
pub fn exchange(s: &Service, c: &Client, code: &str, back: &str, verifier: &str) -> String {
    let all = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", back),
        ("code_verifier", verifier),
    ];
    with_client(s, c, &all)
}

pub fn renewal(s: &Service, c: &Client, renew: &str) -> String {
    with_client(s, c, &[("grant_type", "refresh_token"), ("refresh_token", renew)])
}

pub fn withdrawal(renew: &str) -> String {
    form([("token", renew)].into_iter())
}

impl Refusal {
    /// `code`: the word that the standard has for it. Whatever else there is, is not repeated.
    pub fn of(s: &Service, code: &str) -> Refusal {
        let n = &s.name;
        let (why, ended) = match code {
            "invalid_grant" => (format!("The sign-in at {n} has ended. Sign in again"), true),
            "invalid_client" | "unauthorized_client" => {
                (format!("{n} does not know the client that you gave to Reshell. Give it another one"), true)
            }
            _ => (format!("{n} gives no key to the account"), false),
        };
        Refusal { why, ended }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OURS;

    fn google() -> Service {
        Service::parse("google", OURS[0].1).unwrap()
    }

    #[test]
    fn the_page_is_asked_for_all_that_is_read() {
        let mut s = google();
        s.sign_in.extra = vec![("prompt".into(), "consent".into()), ("state".into(), "mine".into())];
        let u = permission(&s, "id 1", "http://127.0.0.1:8123", "st", "ch").unwrap().whole();
        assert!(u.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=id%201&"), "{u}");
        for part in [
            "&redirect_uri=http%3A%2F%2F127.0.0.1%3A8123&",
            "&response_type=code&",
            "calendar.events.readonly%20https",
            "tasks.readonly&",
            "&state=st&",
            "&code_challenge=ch&code_challenge_method=S256",
            "&prompt=consent",
        ] {
            assert!(u.contains(part), "{part} in {u}");
        }
        assert!(!u.contains("mine"));
    }

    #[test]
    fn only_our_own_answer_counts() {
        let get = |p: &str| match returned(p, "", "s1") {
            Returned::Code(c) => format!("code {c}"),
            Returned::No(w) => w,
            Returned::NotOurs => "-".into(),
        };
        assert_eq!(get("/?state=s1&code=4%2F0a+b&scope=x"), "code 4/0a b");
        assert!(get("/?error=access_denied&state=s1").contains("not allowed"));
        assert!(get("/?error=%3Cscript%3E&state=s1").ends_with("refused the sign-in"));
        assert!(get("/?state=s1").contains("without an answer"));
        for other in [
            "/",
            "/favicon.ico",
            "/?code=a",
            "/?state=s2&code=a",
            "/?state=&code=a",
            "/x?state=s1&code=a",
            "/?state=s1&state=s1&code=a",
            "/?state=%zz&code=a",
            "/?state=%+1&code=a",
        ] {
            assert_eq!(get(other), "-", "{other}");
        }
        assert!(matches!(returned("/back?state=s&code=a", "/back", "s"), Returned::Code(_)));
    }

    #[test]
    fn a_secret_is_sent_only_where_one_is_wanted_and_never_printed() {
        let c = Client { id: "me".into(), secret: Some("made-up&secret".into()) };
        let mut s = google();
        let f = exchange(&s, &c, "co de", "http://127.0.0.1:1", "ver");
        assert_eq!(
            f,
            "grant_type=authorization_code&code=co%20de&redirect_uri=http%3A%2F%2F127.0.0.1%3A1&code_verifier=ver&client_id=me&client_secret=made-up%26secret"
        );
        s.sign_in.secret = false;
        assert_eq!(renewal(&s, &c, "old"), "grant_type=refresh_token&refresh_token=old&client_id=me");
        assert_eq!(withdrawal("a/b"), "token=a%2Fb");
        let g = Grant { access: "secret".into(), seconds: 1, renew: None, scopes: None };
        assert!(!format!("{c:?}{g:?}").contains("secret"));
        assert!(Refusal::of(&s, "invalid_grant").ended && !Refusal::of(&s, "<b>").why.contains("<b>"));
    }
}
