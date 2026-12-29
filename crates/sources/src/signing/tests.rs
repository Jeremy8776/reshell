//! Signing in at a made-up service on this computer, and reading what is in the account.
use super::*;
use crate::fetch::server::{Server, ok, says};
use crate::signing::account::Outcome;
use crate::{Books, BooksNews, Place};
use reshell_service::{Client, Grant, Service};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SERVICE: &str = r#"
name = "Boats"
[sign_in]
allow = "AT/allow"
token = "AT/token"
withdraw = "AT/withdraw"
back = "http://127.0.0.1"
secret = true
client_file = "installed"
[[read]]
what = "Trips"
kind = "event"
needs = ["trips"]
from = "AT/of/{list}?since={from}"
rows = "items"
next = "more"
page = "page"
[read.lists]
from = "AT/lists?x=1"
rows = "items"
id = "id"
only = "on"
[read.take]
id = "id"
title = "t"
start = "at"
[[read]]
what = "Jobs"
kind = "task"
needs = ["jobs"]
hint = "Is it switched on?"
from = "AT/jobs"
[read.take]
id = "id"
title = "t"
done = "state"
done_is = "ready"
"#;

/// What the made-up service knows.
#[derive(Default)]
struct Knows {
    /// The mark of the text that belongs to the code.
    mark: String,
    /// The secret that it takes, and how many it has given.
    renew: String,
    given: u32,
    /// Each time it gives a key, it gives a new secret too.
    turns: bool,
    /// What the person ticks.
    scopes: &'static str,
    jobs: &'static str,
}

struct Made {
    server: Server,
    knows: Arc<Mutex<Knows>>,
    service: Arc<Service>,
}

fn value(form: &str, name: &str) -> String {
    let found = form.split(['&', '?', ' ']).find_map(|p| p.strip_prefix(&format!("{name}=")));
    found.unwrap_or_default().replace("%3A", ":").replace("%2F", "/")
}

fn answer(k: &mut Knows, q: &str) -> Vec<u8> {
    let path = q.split(' ').nth(1).unwrap_or_default();
    let form = q.split("\r\n\r\n").nth(1).unwrap_or_default();
    let key = format!("Authorization: Bearer key-{}\r\n", k.given);
    let no = |w: &str| {
        let b = format!("{{\"error\":\"{w}\",\"error_description\":\"made-up detail\"}}");
        format!("HTTP/1.1 400 Bad\r\nContent-Length: {}\r\n\r\n{b}", b.len()).into_bytes()
    };
    match path.split('?').next().unwrap_or_default() {
        "/token" => {
            if value(form, "client_id") != "me" || value(form, "client_secret") != "hush" {
                return no("invalid_client");
            }
            let good = match &value(form, "grant_type")[..] {
                "authorization_code" => {
                    let mark = random::challenge(&value(form, "code_verifier")).unwrap();
                    value(form, "code") == "code-1" && mark == std::mem::take(&mut k.mark)
                }
                _ => value(form, "refresh_token") == k.renew,
            };
            if !good {
                return no("invalid_grant");
            }
            k.given += 1;
            let first = k.renew.is_empty();
            if first || k.turns {
                k.renew = format!("renew-{}", k.given);
            }
            let renew =
                if first || k.turns { format!(",\"refresh_token\":\"{}\"", k.renew) } else { String::new() };
            let (n, scopes) = (k.given, k.scopes);
            ok(&format!(
                "{{\"access_token\":\"key-{n}\",\"expires_in\":3600,\"token_type\":\"Bearer\",\"scope\":\"{scopes}\"{renew}}}"
            ))
        }
        "/withdraw" if value(form, "token") == k.renew => ok("{}"),
        "/withdraw" => says("500 Oh", ""),
        _ if !q.contains(&key) => says("401 Who", ""),
        "/lists" => ok(r#"{"items":[{"id":"a b","on":true},{"id":"off"},{"id":"c","on":true}]}"#),
        "/of/a%20b" if path.contains("page=2") => {
            ok(r#"{"items":[{"id":"2","t":"Back","at":"2027-01-04T10:00:00Z"},{"id":"3","t":"Odd"}]}"#)
        }
        "/of/a%20b" => ok(r#"{"more":"2","items":[{"id":"1","t":"Out","at":"2027-01-03T10:00:00Z"}]}"#),
        "/of/c" => ok("{}"),
        "/jobs" if k.jobs.is_empty() => says("403 No", ""),
        "/jobs" => ok(k.jobs),
        _ => says("404 Not Found", ""),
    }
}

fn made() -> Made {
    let jobs = r#"[{"id":"1","t":"Paint","state":"ready"}]"#;
    let knows = Arc::new(Mutex::new(Knows { scopes: "trips jobs", jobs, ..Knows::default() }));
    let k = knows.clone();
    let server = Server::new(move |q, _| answer(&mut k.lock().unwrap(), q));
    let service = Service::parse("boats", &SERVICE.replace("AT", &server.at)).unwrap();
    Made { server, knows, service: Arc::new(service) }
}

fn client() -> Client {
    Client { id: "me".into(), secret: Some("hush".into()) }
}

/// As a browser would.
fn browse(at: &str) -> String {
    let (host, path) = at.strip_prefix("http://").unwrap().split_once('/').unwrap();
    let mut c = TcpStream::connect(host).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    c.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
    let mut out = String::new();
    let _ = c.read_to_string(&mut out);
    out
}

type Heard = Receiver<Result<Grant, String>>;

fn begin(m: &Made, client: Client) -> (SigningIn, Heard, String, String) {
    let (tx, rx) = channel();
    let s = sign_in(m.service.clone(), client, move |g| _ = tx.send(g)).unwrap();
    let page = s.page.whole();
    m.knows.lock().unwrap().mark = value(&page, "code_challenge");
    let (back, state) = (value(&page, "redirect_uri"), value(&page, "state"));
    (s, rx, back, state)
}

const SOON: Duration = Duration::from_secs(15);

fn signed(m: &Made) -> Account {
    let (_s, rx, back, state) = begin(m, client());
    browse(&format!("{back}/?code=code-1&state={state}"));
    let Ok(Ok(g)) = rx.recv_timeout(SOON) else { panic!("no key") };
    let (renew, scopes) = (g.renew.unwrap(), g.scopes);
    Account { service: m.service.clone(), client: client(), renew, scopes, signed: 1 }
}

fn titles(o: &Outcome) -> Vec<&str> {
    o.book.as_ref().unwrap().entries.iter().map(|e| &e.item.title[..]).collect()
}

#[test]
fn a_sign_in_ends_with_a_key_and_only_our_own_answer_counts() {
    let m = made();
    let (_s, rx, back, state) = begin(&m, client());
    // One that says nothing holds up nobody.
    let _silent = TcpStream::connect(back.strip_prefix("http://").unwrap()).unwrap();
    for other in
        ["/favicon.ico".into(), "/?code=code-1&state=guess".into(), format!("/x?state={state}&code=a")]
    {
        let said = browse(&format!("{back}{other}"));
        assert!(said.starts_with("HTTP/1.1 404") && !said.contains("connected"), "{said}");
    }
    let said = browse(&format!("{back}/?code=code-1&state={state}"));
    assert!(said.contains("Reshell is connected to Boats") && !said.contains("code-1"), "{said}");
    let Ok(Ok(g)) = rx.recv_timeout(SOON) else { panic!("no key") };
    assert!(g.access == "key-1" && g.renew.as_deref() == Some("renew-1"));
    // Nobody listens any more.
    assert!(TcpStream::connect(back.strip_prefix("http://").unwrap()).is_err());
}

#[test]
fn a_sign_in_that_does_not_work_says_why() {
    let end = |m: &Made, c: Client, with: &str| {
        let (_s, rx, back, state) = begin(m, c);
        let page = browse(&format!("{back}/?state={state}&{with}"));
        let Ok(Err(why)) = rx.recv_timeout(SOON) else { panic!("{with}") };
        assert!(page.contains(&why) && !why.contains("made-up"), "{why}");
        why
    };
    let m = made();
    assert!(end(&m, client(), "error=access_denied").contains("not allowed"));
    assert!(end(&m, client(), "code=stolen").contains("has ended"));
    let other = Client { id: "you".into(), secret: None };
    assert!(end(&m, other, "code=code-1").contains("does not know the client"));
    m.knows.lock().unwrap().scopes = "something";
    assert!(end(&m, client(), "code=code-1").contains("nothing was ticked"));

    // One that is stopped is quiet, and nobody listens any more.
    let (s, rx, back, _) = begin(&m, client());
    drop(s);
    assert!(rx.recv_timeout(SOON).is_err());
    assert!(TcpStream::connect(back.strip_prefix("http://").unwrap()).is_err());
}

#[test]
fn an_account_is_read_with_all_its_lists_and_pages() {
    let m = made();
    let a = signed(&m);
    let o = read(&a, Keys::default());
    assert_eq!(titles(&o), ["Out", "Back", "Paint"]);
    let b = o.book.as_ref().unwrap();
    assert!(b.entries[2].item.done && b.lacks.is_none());
    assert_eq!((b.left, b.why.as_deref()), (1, Some("in Trips: it has no day")));
    // The key is used until it ends, and a new one is asked for when the service does not take it any more.
    let before = m.knows.lock().unwrap().given;
    let o = read(&a, o.keys);
    assert_eq!(m.knows.lock().unwrap().given, before);
    m.knows.lock().unwrap().given += 1;
    assert_eq!(titles(&read(&a, o.keys)).len(), 3);
    let asked = m.server.asked();
    assert!(asked.iter().all(|q| !q.contains("/of/off")), "only those that are on");
    assert!(asked.iter().any(|q| q.contains("/of/a%20b?since=20") && q.contains("&page=2")));
}

#[test]
fn a_part_that_is_shut_takes_nothing_from_the_rest() {
    let m = made();
    let mut a = signed(&m);
    m.knows.lock().unwrap().jobs = "";
    let o = read(&a, Keys::default());
    assert_eq!(titles(&o), ["Out", "Back"]);
    let lacks = o.book.unwrap().lacks.unwrap();
    assert!(lacks.starts_with("Jobs: ") && lacks.ends_with("does not let us in (403). Is it switched on?"));
    a.scopes = Some(vec!["jobs".into()]);
    let o = read(&a, o.keys);
    let why = o.book.unwrap_err();
    assert!(why.starts_with("Trips was not ticked at the sign-in. Jobs: "), "{why}");
    a.scopes = Some(vec!["trips".into()]);
    assert_eq!(read(&a, o.keys).book.unwrap().lacks.unwrap(), "Jobs was not ticked at the sign-in");
    // The service has taken the access back.
    m.knows.lock().unwrap().renew = "other".into();
    let o = read(&a, Keys::default());
    assert!(o.ended && o.book.unwrap_err().contains("has ended. Sign in again"));
}

#[test]
fn a_new_secret_is_told_and_does_not_begin_it_all_again() {
    let m = made();
    m.knows.lock().unwrap().turns = true;
    let a = signed(&m);
    assert!(!format!("{:?}", Place::Account(Arc::new(signed_again(&a)))).contains("renew"));
    let (tx, rx) = channel();
    let mut b = Books::new(move |n: BooksNews| _ = tx.send(n));
    b.watch(vec![(4, Place::Account(Arc::new(signed_again(&a))))]);
    let n = rx.recv_timeout(SOON).unwrap();
    assert_eq!((n.id, n.ended, n.renewed), (4, false, Some((1, "renew-2".into()))));
    // Kept, and handed over again with the next order.
    let kept = Account { renew: "renew-2".into(), ..signed_again(&a) };
    b.watch(vec![(4, Place::Account(Arc::new(kept)))]);
    assert!(rx.recv_timeout(Duration::from_secs(1)).is_err());
    b.again(4);
    assert_eq!(rx.recv_timeout(SOON).unwrap().renewed, None);
}

fn signed_again(a: &Account) -> Account {
    Account {
        service: a.service.clone(),
        client: a.client.clone(),
        renew: a.renew.clone(),
        scopes: a.scopes.clone(),
        signed: a.signed,
    }
}

#[test]
fn access_is_given_back() {
    let m = made();
    let a = signed(&m);
    let give = |renew: &str| {
        let (tx, rx) = channel();
        withdraw(m.service.clone(), renew.into(), move |w| _ = tx.send(w));
        rx.recv_timeout(SOON).unwrap()
    };
    assert_eq!(give(&a.renew), Ok(()));
    let why = give("wrong").unwrap_err();
    assert!(why.contains("at Boats as well, because Boats could not be told") && !why.contains("wrong"));
}

#[test]
fn the_file_of_a_client_is_read() {
    let m = made();
    let c =
        client_in(&m.service, r#"{"installed":{"client_id":" me ","client_secret":"hush","x":1}}"#).unwrap();
    assert!(c == client());
    for (bad, why) in [
        ("hush", "not JSON"),
        (r#"{"web":{"client_id":"hush"}}"#, "a desktop app"),
        (r#"{"installed":{"id":"hush"}}"#, "no client_id"),
    ] {
        let e = client_in(&m.service, bad).unwrap_err();
        assert!(e.contains(why) && !e.contains("hush"), "{e}");
    }
}
