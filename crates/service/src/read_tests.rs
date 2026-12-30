//! Tests of the descriptions: the ones that come with Reshell, and what is said about those with a mistake.
use super::*;
use crate::OURS;

const SMALL: &str = r#"
name = "Boats"
[sign_in]
allow = "https://boats.example.org/allow"
token = "https://boats.example.org/token"
back = "http://localhost/reshell"
[[read]]
what = "Trips"
kind = "event"
needs = ["trips", "more"]
from = "https://api.example.org/trips"
[read.take]
id = "id"
title = "name"
start = "at"
"#;

#[test]
fn the_guide_has_every_name_and_its_example_works() {
    let guide = include_str!("../../../docs/SERVICES.md");
    let one = guide.split("```toml").nth(1).and_then(|t| t.split("```").next()).unwrap();
    let s = Service::parse("boats", one).unwrap();
    assert_eq!((s.reads.len(), s.scopes().len()), (2, 3));
    // The example has every name that there is, so each of them has to be in a table as well.
    let names = one.lines().filter_map(|l| l.split_once(" = ")).map(|(n, _)| n.trim());
    let missing: Vec<_> = names.filter(|n| !guide.contains(&format!("`{n}`"))).collect();
    assert!(missing.is_empty(), "not explained in docs/SERVICES.md: {missing:?}");
    let source = [include_str!("read.rs"), include_str!("refused.rs")];
    let source = source.map(|s| s.split("#[cfg(test)]").next().unwrap()).concat();
    let known = source.split(|c| "(\n".contains(c)).filter_map(|p| p.strip_prefix('"')?.split_once('"'));
    let known = known
        .map(|k| k.0)
        .filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
    // A name of its own, or that of a part, such as [read.take].
    let there = |k: &&str| guide.contains(&format!("`{k}`")) || guide.contains(&format!("{k}]"));
    let missing: Vec<_> = known.filter(|k| !there(k)).collect();
    assert!(missing.is_empty(), "not in docs/SERVICES.md: {missing:?}");
}

fn day(s: &str) -> Day {
    Day::parse(s).unwrap()
}

#[test]
fn those_of_reshell_make_sense() {
    for (id, text) in OURS {
        let s = Service::parse(id, text).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(s.sign_in.token.https && s.hosts().iter().all(|h| h.starts_with("https://")));
        assert!(s.reads.iter().all(|r| !r.needs.is_empty()), "{id} has to say what each read needs");
    }
}

#[test]
fn google_is_asked_for_little_and_at_its_own_hosts() {
    let s = Service::parse("google", OURS[0].1).unwrap();
    let hosts =
        ["https://oauth2.googleapis.com", "https://tasks.googleapis.com", "https://www.googleapis.com"];
    assert_eq!(s.hosts(), hosts);
    assert_eq!(s.scopes().len(), 3);
    assert!(s.scopes().iter().all(|s| s.ends_with(".readonly")), "only to read");

    let u = s.reads[0].address("a b@x.org/../c", day("2027-01-03"), Some("p/2")).unwrap();
    assert_eq!(u.host.name(), "www.googleapis.com");
    assert!(u.path().starts_with("/calendar/v3/calendars/a%20b%40x.org%2F..%2Fc/events?"));
    assert!(u.path().contains("&timeMin=2026-07-07T00:00:00Z&timeMax=2028-02-07T00:00:00Z&"));
    assert!(u.path().ends_with("&pageToken=p%2F2"));
    let u = s.reads[1].lists_address(day("2027-01-03"), None).unwrap().unwrap();
    assert!(u.path().starts_with("/tasks/v1/users/@me/lists?") && !u.path().contains("pageToken"));
}

#[test]
fn a_small_one_needs_little() {
    let s = Service::parse("boats", SMALL).unwrap();
    assert_eq!((&s.sign_in.back[..], &s.sign_in.back_path[..]), ("localhost", "/reshell"));
    assert_eq!((s.sign_in.secret, s.register.is_some(), s.scopes()), (false, false, vec!["trips", "more"]));
    assert_eq!((s.reads[0].days, s.reads[0].rows.len()), ((180, 400), 0));
    assert!(s.reads[0].lists_address(day("2027-01-03"), None).is_none());
}

#[test]
fn a_mistake_is_named() {
    let with = |from: &str, to: &str| {
        assert!(SMALL.contains(from), "{from}");
        Service::parse("boats", &SMALL.replacen(from, to, 1)).unwrap_err()
    };
    for (from, to, why) in [
        ("name = \"Boats\"", "", "name is missing"),
        ("[sign_in]", "[sign]", "[sign_in] is missing"),
        (
            "https://boats.example.org/allow",
            "http://boats.example.org/allow",
            "allow in [sign_in] is no address",
        ),
        (
            "https://boats.example.org/token",
            "http://192.168.1.5:80/token",
            "token in [sign_in] has to begin with https",
        ),
        ("http://localhost/reshell", "https://example.org/", "back in [sign_in] is \"http://127.0.0.1\""),
        ("http://localhost/reshell", "http://localhost.evil.org", "back in [sign_in] is"),
        ("http://localhost/reshell", "http://localhost/a?b", "back in [sign_in] is"),
        ("back =", "bakc =", "back in [sign_in] is missing"),
        ("needs =", "need =", "need in [[read]] is no name"),
        ("[\"trips\", \"more\"]", "\"trips\"", "needs in [[read]] is a list of texts"),
        ("\"event\"", "\"party\"", "kind in [[read]] is \"event\""),
        ("https://api.example.org/trips", "https://{list}.example.org/trips", "after its host"),
        (
            "https://api.example.org/trips",
            "https://api.example.org/{list}",
            "only have these gaps: {from}, {to}",
        ),
        ("https://api.example.org/trips", "https://api.example.org", "has to have a /"),
        ("title = \"name\"", "", "title in [read.take] is missing"),
        ("start = \"at\"", "", "an event needs day or start"),
        ("what = \"Trips\"", "what = \"Trips\"\ndays = [1]", "days in [[read]] is two numbers"),
        ("[[read]]", "[refused]\nresaon = [\"a\"]\n[[read]]", "resaon in [refused] is no name"),
        ("[[read]]", "[refused]\nlink = [\"a\"]\n[[read]]", "hosts in [refused] is missing"),
        ("[[read]]", "[refused]\nhosts = [\"https://a.org/\"]\n[[read]]", "is not a web host"),
        ("[[read]]", "[refused]\nhosts = [\"localhost:80\"]\n[[read]]", "only have hosts on the internet"),
        ("[[read]]", "[refused]\nknown = 1\n[[read]]", "known in [refused] has to be written in [["),
        (
            "[[read]]",
            "[[refused.known]]\nreasons = [\"a\"]\nmeans = \"off\"\nwhy = \"b\"\n[[read]]",
            "reason in [refused] is missing",
        ),
        (
            "[[read]]",
            "[[refused.known]]\nreasons = [\"a\"]\nmeans = \"gone\"\nwhy = \"b\"\n[[read]]",
            "means in [[refused.known]] is \"off\"",
        ),
        ("what = \"Trips\"", "what = \"Trips\"\nnext = \"n\"", "next in [[read]] and page belong"),
    ] {
        let e = with(from, to);
        assert!(e.contains(why), "{e}\nshould have: {why}");
    }
    assert!(Service::parse("x", "name = ").unwrap_err().starts_with("it is not TOML"));
}
