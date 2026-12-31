use super::server::{Server, ok, says};
use super::*;
use std::io::Write;

fn url(s: &str) -> Url {
    Url::parse(s).unwrap_or_else(|e| panic!("{s}: {e}"))
}
fn key() -> Vec<(String, String)> {
    vec![("Authorization".into(), "Bearer hunter2".into())]
}
/// With the key, and allowed to go to the host of `at` and to `more`.
fn get(at: &str, more: &[&str]) -> Result<Vec<u8>, Trouble> {
    let u = url(at);
    let allowed: Vec<Host> = more.iter().map(|m| url(m).host).chain([u.host.clone()]).collect();
    fetch_by(&u, &key(), &allowed, Duration::from_secs(3), None)
}
fn why(r: Result<Vec<u8>, Trouble>) -> String {
    let e = r.map(|b| b.len()).unwrap_err().why;
    assert!(!e.contains("hunter2") && !e.contains("/secret"), "{e}");
    e
}

#[test]
fn the_question_says_nothing_about_the_person() {
    let s = Server::new(|_, _| ok("hello"));
    assert_eq!(get(&format!("{}/a/b?c=d%20e", s.at), &[]).unwrap(), b"hello");
    let asked = s.asked();
    let mut lines: Vec<&str> = asked[0].trim_end().lines().collect();
    assert_eq!(lines.remove(0), "GET /a/b?c=d%20e HTTP/1.1");
    lines.sort();
    let want = [
        "Accept-Encoding: gzip".to_string(),
        "Authorization: Bearer hunter2".into(),
        "Connection: Close".into(),
        format!("Host: localhost:{}", s.port),
        "User-Agent: Reshell".into(),
    ];
    assert_eq!(lines, want);
}

/// As Open-Meteo does: packed in the way that it likes best among those that are offered.
#[test]
fn a_packed_answer_is_unpacked() {
    let s = Server::new(|q, _| {
        let offered = q.lines().find(|l| l.starts_with("Accept-Encoding")).unwrap_or_default();
        let (how, body): (_, &[u8]) = if offered.contains("deflate") {
            ("deflate", b"x\x9c\xcbH\xcd\xc9\xc9\x07\x00\x06,\x02\x15")
        } else {
            ("gzip", b"\x1f\x8b\x08\0\0\0\0\0\x02\n\xcbH\xcd\xc9\xc9\x07\0\x86\xa6\x106\x05\0\0\0")
        };
        let head =
            format!("HTTP/1.1 200 OK\r\nContent-Encoding: {how}\r\nContent-Length: {}\r\n\r\n", body.len());
        [head.as_bytes(), body].concat()
    });
    assert_eq!(get(&s.at, &[]).unwrap(), b"hello");
}

#[test]
fn no_cookie_is_kept_and_nobody_is_signed_in() {
    let s = Server::new(|q, _| match q.contains("/set") {
        true => says("302 Found", "Set-Cookie: a=b\r\nLocation: /next\r\n"),
        false => says("401 Unauthorized", "WWW-Authenticate: Negotiate\r\nWWW-Authenticate: NTLM\r\n"),
    });
    assert!(why(get(&format!("{}/set", s.at), &[])).contains("does not let us in"));
    let asked = s.asked();
    // A sign-in would come as a third question.
    assert_eq!(asked.len(), 2);
    assert!(asked.iter().all(|a| !a.contains("Cookie") && !a.contains("Negotiate") && !a.contains("NTLM")));
    assert!(asked[1].contains("hunter2"), "the same host");
}

#[test]
fn sent_on_only_to_allowed_hosts() {
    let other = Server::new(|_, _| ok("other"));
    let at = other.at.clone();
    let s = Server::new(move |q, _| {
        let to = match q.split(' ').nth(1).unwrap() {
            "/other" => format!("{at}/secret"),
            "/public" => "https://example.org/secret".into(),
            "/file" => "file:///C:/secret".into(),
            "/plain" => "http://example.org/secret".into(),
            "/name" => at.replace("localhost", "127.0.0.1"),
            "/none" => String::new(),
            "/round" => "/round".into(),
            _ => return ok("here"),
        };
        says("302 Found", &format!("Location: {to}\r\n"))
    });
    let from = |p: &str| format!("{}{p}", s.at);
    assert!(why(get(&from("/other"), &[])).contains("another host"));
    assert_eq!(other.connections(), 0);
    assert_eq!(get(&from("/other"), &[&other.at]).unwrap(), b"other");
    // The key stays with the one it was for.
    assert!(s.asked().iter().all(|a| a.contains("hunter2")));
    assert!(other.asked().iter().all(|a| !a.contains("hunter2")));
    assert!(why(get(&from("/public"), &[])).contains("another host"));
    // The same computer under another name is another host.
    assert!(why(get(&from("/name"), &[&other.at])).contains("another host"));
    for p in ["/file", "/plain"] {
        assert!(why(get(&from(p), &[])).contains("nowhere"), "{p}");
    }
    assert!(why(get(&from("/round"), &[])).contains("in circles"));
    assert_eq!(other.connections(), 1);
}

#[test]
fn a_public_name_that_leads_home_is_not_asked() {
    let s = Server::new(|_, _| ok("home"));
    // As if the name server of example.org said that it is on this computer.
    for home in ["127.0.0.1", "localhost", "::1"] {
        let u = url(&format!("https://example.org:{}/secret", s.port));
        let r = fetch_by(&u, &key(), std::slice::from_ref(&u.host), Duration::from_secs(5), Some(home));
        let e = why(r);
        assert!(e.contains("leads to a device at home") || e.contains("proxy"), "{e}");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!((s.asked().len(), s.connections()), (0, 0), "{home}");
    }
    // A name can lead somewhere else a moment later. Then somebody may hear a knock, and nothing is said.
    let u = url(&format!("https://example.org:{}/secret", s.port));
    let until = Instant::now() + Duration::from_secs(5);
    let e = wire::go(&u, &key(), None, Most { good: MOST, no: 0 }, until, Some("127.0.0.1"), None)
        .map(|r| r.status)
        .unwrap_err();
    assert!(e.contains("leads to a device at home"), "{e}");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(s.asked().len(), 0);
    // Nor is this computer anywhere else.
    let u = url(&format!("http://localhost:{}/", s.port));
    let r = fetch_by(&u, &[], std::slice::from_ref(&u.host), Duration::from_secs(2), Some("192.0.2.1"));
    assert!(why(r).contains("not where it should be"));
}

#[test]
fn a_megabyte_and_not_one_byte_more() {
    let s = Server::new(|q, c| match q.split(' ').nth(1).unwrap() {
        "/fits" => ok(&"a".repeat(MOST)),
        "/over" => ok(&"a".repeat(MOST + 1)),
        _ => {
            // Without an end, and without saying how long it is.
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\n\r\n");
            while c.write_all(&[b'a'; 65536]).is_ok() {}
            vec![]
        }
    });
    assert_eq!(get(&format!("{}/fits", s.at), &[]).unwrap().len(), MOST);
    for p in ["/over", "/endless"] {
        assert!(why(get(&format!("{}{p}", s.at), &[])).contains("larger than 1 MB"), "{p}");
    }
}

#[test]
fn slow_ones_are_left() {
    let s = Server::new(|q, c| {
        let drip = |c: &mut std::net::TcpStream, what: &[u8]| {
            for _ in 0..200 {
                if c.write_all(what).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        match q.split(' ').nth(1).unwrap() {
            "/silent" => std::thread::sleep(Duration::from_secs(6)),
            "/headers" => {
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nX: ");
                drip(c, b"a");
            }
            _ => {
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n");
                drip(c, b"a");
            }
        }
        vec![]
    });
    let all = ["/silent", "/headers", "/body"].map(|p| {
        let at = format!("{}{p}", s.at);
        std::thread::spawn(move || {
            let began = Instant::now();
            let u = url(&at);
            let r = fetch_by(&u, &[], std::slice::from_ref(&u.host), Duration::from_secs(1), None);
            (why(r), began.elapsed())
        })
    });
    for t in all {
        let (e, took) = t.join().unwrap();
        assert!(e.contains("longer than"), "{e}");
        assert!(took < Duration::from_millis(1800), "{took:?}");
    }
}

#[test]
fn odd_servers_do_no_harm() {
    let s = Server::new(|q, _| match q.split(' ').nth(1).unwrap() {
        "/nothing" => vec![],
        "/noise" => vec![0xff; 300],
        "/short" => b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nabc".to_vec(),
        "/headers" => format!("HTTP/1.1 200 OK\r\nX: {}\r\n\r\n", "a".repeat(300_000)).into(),
        "/gzip" => b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 3\r\n\r\nabc".to_vec(),
        "/empty" => says("204 No Content", ""),
        "/later" => says("503 Busy", "Retry-After: 120\r\n"),
        "/much_later" => says("429 Slow", "Retry-After: 99999999\r\n"),
        "/date" => says("503 Busy", "Retry-After: Sat, 01 Jan 2000 00:00:00 GMT\r\n"),
        _ => says("404 Not Found", ""),
    });
    let from = |p: &str| get(&format!("{}{p}", s.at), &[]);
    for p in ["/nothing", "/noise", "/headers"] {
        why(from(p));
    }
    for p in ["/short", "/gzip"] {
        // Windows may give what there is, or say that it broke off. Both end here.
        let _ = from(p);
    }
    assert_eq!(from("/empty").unwrap(), b"");
    assert!(why(from("/x")).contains("(404)"));
    let wait = |p: &str| from(p).unwrap_err().wait.map(|w| w.as_secs());
    let day = LONGEST_WAIT.as_secs();
    assert_eq!(
        [wait("/later"), wait("/much_later"), wait("/date"), wait("/x")],
        [Some(120), Some(day), Some(0), None]
    );

    // Nobody is there.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    assert!(why(get(&format!("http://127.0.0.1:{port}/secret"), &[])).contains("does not answer"));
}

/// A server that keeps its connections open, as most do.
#[test]
fn one_question_after_the_other_to_a_server_that_keeps_connections_open() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let u = Url::parse(&format!("http://localhost:{}/a", l.local_addr().unwrap().port())).unwrap();
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = count.clone();
    std::thread::spawn(move || {
        for mut c in l.incoming().map_while(Result::ok) {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::spawn(move || {
                let (mut got, mut b) = (vec![], [0; 4096]);
                while let Ok(n @ 1..) = c.read(&mut b) {
                    got.extend_from_slice(&b[..n]);
                    if got.windows(4).any(|w| w == b"\r\n\r\n") {
                        got.clear();
                        let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi");
                    }
                }
            });
        }
    });
    let all: Vec<_> = (0..4).map(|_| fetch(&u, &[], std::slice::from_ref(&u.host))).collect();
    let connections = count.load(std::sync::atomic::Ordering::SeqCst);
    assert!(all.iter().all(|a| a.as_deref() == Ok(b"hi")), "{all:?}, over {connections} connections");
    // Where it goes is looked at when a connection is made, so each question makes its own.
    assert_eq!(connections, 4);
}

/// One that goes through a proxy at this server. Its host does not exist, so nothing else could answer.
fn through(s: &Server, form: Option<&str>) -> Result<u32, String> {
    let until = Instant::now() + Duration::from_secs(5);
    let most = Most { good: MOST, no: 0 };
    wire::through(
        &url("https://nobody.example/secret?key=1"),
        &key(),
        form,
        most,
        until,
        &format!("127.0.0.1:{}", s.port),
    )
    .map(|r| r.status)
}

#[test]
fn a_proxy_hears_the_host_and_no_sign_in() {
    let s = Server::new(|_, _| {
        b"HTTP/1.1 407 Who\r\nProxy-Authenticate: Negotiate\r\nProxy-Authenticate: NTLM\r\nProxy-Authenticate: Basic realm=\"x\"\r\n\
          Content-Length: 0\r\n\r\n"
            .to_vec()
    });
    for form in [None, Some("a=b")] {
        let e = through(&s, form).unwrap_err();
        assert!(e.contains("name and a password") && e.contains(crate::proxy::PROXY_SETTING), "{e}");
    }
    let asked = s.asked();
    // Once each. A second try would be one with the account of the person.
    assert_eq!(asked.len(), 2, "{asked:?}");
    for q in asked {
        let low = q.to_ascii_lowercase();
        assert!(low.starts_with("connect nobody.example:443"), "{q}");
        assert!(!low.contains("authorization") && !low.contains("secret") && !low.contains("key"), "{q}");
    }
}

#[test]
fn a_proxy_that_is_in_the_way_is_named() {
    let s = Server::new(|_, _| b"HTTP/1.1 200 OK\r\n\r\nnot what was promised".to_vec());
    let e = through(&s, None).unwrap_err();
    assert!(e.contains("nobody.example") && e.contains("through the proxy of Windows"), "{e}");
    // One that was there a moment ago.
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let until = Instant::now() + Duration::from_secs(8);
    let e = wire::through(
        &url("https://nobody.example/"),
        &[],
        None,
        Most { good: MOST, no: 0 },
        until,
        &format!("127.0.0.1:{}", gone),
    );
    assert!(e.map(|r| r.status).unwrap_err().contains("proxy of Windows"));
}

#[test]
fn what_a_proxy_brings_is_read_like_any_answer() {
    let s =
        Server::new(|q, _| ok(if q.starts_with("GET http://192.168.77.77/x ") { "through" } else { "?" }));
    let until = Instant::now() + Duration::from_secs(5);
    // `ask` never takes this way for a device at home. Here it saves a server with a certificate.
    let u = url("http://192.168.77.77:80/x");
    let r = wire::through(&u, &[], None, Most { good: MOST, no: 0 }, until, &format!("127.0.0.1:{}", s.port));
    assert_eq!(r.map(|r| r.body), Ok(b"through".to_vec()));
}
