//! Signs in: waits on this computer for the browser to come back from the page of the service, and turns what it brings
//! into a key.
//!
//! Invariants:
//! - Only this computer can knock, at a port that is another one each time, and only for a few minutes.
//! - Only the answer to our own question counts. Whatever else comes gets a page that says nothing, and changes nothing.
//! - What it brings is of no use to anybody who has seen it on the way, because the text that belongs to it stays here.
use super::keys::ask;
use super::random::{challenge, fresh};
use reshell_address::Url;
use reshell_service::{Client, Grant, Returned, Service, exchange, permission, returned};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(300);
/// Between two looks. Nobody notices it after a click in the browser.
const EVERY: Duration = Duration::from_millis(100);
/// For the few letters that a browser sends.
const TALK: Duration = Duration::from_secs(5);
const MOST_LETTERS: usize = 16 * 1024;
/// A browser opens some connections that it never uses.
const MOST_AT_ONCE: usize = 16;

/// Somebody is signing in, until this goes away.
pub struct SigningIn {
    stop: Arc<AtomicBool>,
    /// The page that has to be opened in the browser.
    pub page: Url,
}

impl std::fmt::Debug for SigningIn {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.page.fmt(f)
    }
}

impl Drop for SigningIn {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
    }
}

/// `tell` hears once what came of it, on a thread of its own. When the sign-in was stopped it hears nothing.
pub fn sign_in(
    s: Arc<Service>,
    client: Client,
    tell: impl FnOnce(Result<Grant, String>) + Send + 'static,
) -> Result<SigningIn, String> {
    let no = |_| "Windows does not let Reshell wait for the browser".to_string();
    let l = TcpListener::bind("127.0.0.1:0").map_err(no)?;
    l.set_nonblocking(true).map_err(no)?;
    let port = l.local_addr().map_err(no)?.port();
    let back = format!("http://{}:{port}{}", s.sign_in.back, s.sign_in.back_path);
    let by_chance = || fresh().ok_or("Windows has no secret number for the sign-in".to_string());
    let (state, verifier) = (by_chance()?, by_chance()?);
    let mark = challenge(&verifier).ok_or("Windows cannot make the mark for the sign-in")?;
    let page = permission(&s, &client.id, &back, &state, &mark)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let wait = move || {
        let end = |code: String| {
            let g = ask(&s, &exchange(&s, &client, &code, &back, &verifier)).map_err(|n| n.trouble.why)?;
            let may = |needs: &[String]| allowed(needs, g.scopes.as_deref());
            if !s.reads.iter().any(|r| may(&r.needs)) {
                return Err("Nothing was connected, because nothing was ticked that Reshell can show".into());
            }
            match g.renew {
                None => Err(format!("{} gives only a key that ends soon, so it was not kept", s.name)),
                Some(_) => Ok(g),
            }
        };
        if let Some(what) = listen(&l, &s, &state, &stopped, end) {
            tell(what);
        }
    };
    std::thread::Builder::new().name("sign in".into()).spawn(wait).map_err(no)?;
    Ok(SigningIn { stop, page })
}

/// Whether the person has said yes to all of these. A service that does not say it has given what was asked for.
pub fn allowed(needs: &[String], given: Option<&[String]>) -> bool {
    given.is_none_or(|g| needs.iter().all(|n| g.contains(n)))
}

/// `None`: it was stopped.
fn listen(
    l: &TcpListener,
    s: &Service,
    state: &str,
    stop: &AtomicBool,
    end: impl FnOnce(String) -> Result<Grant, String>,
) -> Option<Result<Grant, String>> {
    let until = Instant::now() + LONGEST;
    let (tell, all) = channel();
    let busy = Arc::new(());
    while !stop.load(SeqCst) {
        if Instant::now() > until {
            return Some(Err(format!("Nobody came back from {} within 5 minutes", s.name)));
        }
        // Each on a thread of its own, because one that says nothing must not hold up the one that matters.
        while let Ok((c, _)) = l.accept() {
            if Arc::strong_count(&busy) <= MOST_AT_ONCE {
                let (tell, busy) = (tell.clone(), busy.clone());
                let hear = move || {
                    hear(c, &tell);
                    drop(busy);
                };
                let _ = std::thread::Builder::new().name("browser".into()).spawn(hear);
            }
        }
        let Ok((path, mut c)) = all.recv_timeout(EVERY) else { continue };
        let what = match returned(&path, &s.sign_in.back_path, state) {
            Returned::NotOurs => {
                say(&mut c, "404 Not Found", "There is nothing here", "");
                continue;
            }
            Returned::No(why) => Err(why),
            Returned::Code(code) => end(code),
        };
        match &what {
            Ok(_) => say(&mut c, "200 OK", &format!("Reshell is connected to {}", s.name), CLOSE),
            Err(why) => say(&mut c, "200 OK", why, CLOSE),
        }
        return Some(what);
    }
    None
}

const CLOSE: &str = "You can close this page and go back to Reshell.";

/// Take the first line of what a browser says.
fn hear(mut c: TcpStream, tell: &Sender<(String, TcpStream)>) {
    let until = Instant::now() + TALK;
    let _ = (c.set_nonblocking(false), c.set_write_timeout(Some(TALK)));
    let (mut got, mut b) = (vec![], [0; 2048]);
    while !got.windows(4).any(|w| w == b"\r\n\r\n") {
        let rest = until.saturating_duration_since(Instant::now());
        if rest.is_zero() || got.len() > MOST_LETTERS || c.set_read_timeout(Some(rest)).is_err() {
            return;
        }
        match c.read(&mut b) {
            Ok(n) if n > 0 => got.extend_from_slice(&b[..n]),
            _ => return,
        }
    }
    let text = String::from_utf8_lossy(&got);
    let mut words = text.lines().next().unwrap_or_default().split(' ');
    if let (Some("GET"), Some(path)) = (words.next(), words.next()) {
        let _ = tell.send((path.into(), c));
    }
}

fn say(c: &mut TcpStream, status: &str, title: &str, more: &str) {
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let page = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><title>Reshell</title><style>body{{font:16px/1.5 'Segoe UI Variable','Segoe UI',sans-serif;max-width:32em;margin:20vh auto;padding:0 1.5em;color-scheme:light dark;background:Canvas;color:CanvasText}}h1{{font-size:1.4em;font-weight:600}}</style><h1>{}</h1><p>{}</p></html>",
        safe(title),
        safe(more)
    );
    let head = "Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nConnection: close";
    let _ = c.write_all(
        format!("HTTP/1.1 {status}\r\n{head}\r\nContent-Length: {}\r\n\r\n{page}", page.len()).as_bytes(),
    );
}
