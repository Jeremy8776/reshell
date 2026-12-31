//! One question to one host over WinHTTP, and nothing more: no way on to another address, no cookies, no sign-in by Windows, no
//! certificate of the person, and a proxy only when the person wants it. What to make of the answer is up to `fetch`.
//!
//! Invariants:
//! - Where a host is gets looked at before anything goes there, and again when Windows connects. A host may only be where [`Host::connects`] says, whatever the name
//!   server claims. When Windows does not say where it goes, nothing is taken from there.
//! - Through a proxy that cannot be seen, because the proxy looks for the name. Then only what this computer finds out by itself counts,
//!   and a name that leads home as far as it knows is not asked. The proxy sees the host, and gets no name and no password.
//! - Each question has a connection of its own, because the look above happens when one is made.
//! - Nothing takes longer than `until`, however slowly the other side talks.
//! - What Windows may still write to belongs to [`Ear`], and lives until Windows has let go of the request.
//! - No message has the address, a header or a piece of the answer in it.
use crate::proxy::{self, PROXY_SETTING, Way};
use reshell_address::{Host, Url};
use std::ffi::c_void;
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

/// Read at a time.
const PIECE: usize = 16 * 1024;
/// For what a server says when it says no. That it does is known by then, so nobody waits long for it.
const LONGEST_NO: Duration = Duration::from_secs(5);
/// For a name that a proxy looks for as well. Many networks with one do not know the names of the internet themselves.
const LONGEST_LOOK: Duration = Duration::from_secs(2);

/// The number with which a proxy asks who is there.
const PROXY_WANTS: u32 = 407;

/// Bytes of an answer.
#[derive(Clone, Copy)]
pub struct Most {
    pub good: usize,
    /// Of one with a status from 400 to 499. 0: nobody wants to know what is in it.
    pub no: usize,
}

pub struct Reply {
    pub status: u32,
    /// Where it sends us on to.
    pub location: Option<String>,
    /// When to ask again, as it stands in the answer.
    pub retry: Option<String>,
    /// Only with a status from 200 to 299, when a form was sent, or when somebody wants to know why it says no. Of that last kind
    /// nothing is here when it was too long, too slow or broken.
    pub body: Vec<u8>,
}

/// What Windows says about a request, on a thread of its own.
enum Step {
    Sent,
    Headers,
    /// So many bytes are in the buffer.
    Read(usize),
    Failed(u32),
    /// It would have gone somewhere it must not go.
    Refused,
}

/// What the callback has.
struct Ear {
    tell: Sender<Step>,
    host: Host,
    /// What it connects to is a proxy, which Windows has named.
    through: bool,
    /// A connection has been looked at.
    seen: AtomicBool,
    closed: Arc<AtomicBool>,
    /// Never touched here. It is only kept for as long as Windows may write to it.
    _buffer: Arc<Buffer>,
    /// The same: Windows reads it for as long as it likes.
    _form: Arc<Vec<u8>>,
}

struct Buffer(std::cell::UnsafeCell<[u8; PIECE]>);
// SAFETY: Windows writes to it between `WinHttpReadData` and `Step::Read`, and it is read only after that step.
unsafe impl Sync for Buffer {}
unsafe impl Send for Buffer {}

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Result<Handle, String> {
        if h.is_null() { Err(windows::core::Error::from_thread().message()) } else { Ok(Handle(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: made by WinHTTP and closed once, here.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// The request itself, which the callback may close as well.
struct Request(*mut c_void, Arc<AtomicBool>);

impl Drop for Request {
    fn drop(&mut self) {
        close(self.0, &self.1);
    }
}

fn close(request: *mut c_void, closed: &AtomicBool) {
    if !closed.swap(true, SeqCst) {
        // SAFETY: whoever comes first closes it, and nobody else.
        let _ = unsafe { WinHttpCloseHandle(request) };
    }
}

unsafe extern "system" fn heard(
    request: *mut c_void,
    ear: usize,
    status: u32,
    info: *mut c_void,
    length: u32,
) {
    let at = ear as *mut Ear;
    if at.is_null() {
        return;
    }
    if status == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING {
        // SAFETY: the last call for this request, and the box came from `ask`.
        drop(unsafe { Box::from_raw(at) });
        return;
    }
    // SAFETY: it lives until the call above.
    let ear = unsafe { &*at };
    let step = match status {
        WINHTTP_CALLBACK_STATUS_CONNECTING_TO_SERVER | WINHTTP_CALLBACK_STATUS_CONNECTED_TO_SERVER => {
            // SAFETY: for these two it is the number of the other side as text.
            let to = unsafe { PCWSTR(info.cast()).to_string() }.unwrap_or_default();
            let to = to.trim_start_matches('[').split([']', '%']).next().unwrap_or("").parse::<IpAddr>();
            if to.is_ok_and(|ip| ear.through || ear.host.connects(ip)) {
                ear.seen.store(true, SeqCst);
                return;
            }
            let _ = ear.tell.send(Step::Refused);
            let closed = ear.closed.clone();
            return close(request, &closed);
        }
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE if !ear.seen.load(SeqCst) => Step::Refused,
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE => Step::Sent,
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => Step::Headers,
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE => Step::Read(length as usize),
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
            // SAFETY: that is what it is for this one.
            Step::Failed(unsafe { info.cast::<WINHTTP_ASYNC_RESULT>().as_ref() }.map_or(0, |r| r.dwError))
        }
        _ => return,
    };
    let _ = ear.tell.send(step);
}

/// Look where the name leads before anything goes there. The callback looks again at what Windows really does, but then
/// the other side can have noticed already that somebody knocked.
fn look_up(host: &Host, name: &str, until: Instant) -> Result<(), String> {
    let (tell, all) = channel();
    let to = (name.to_string(), host.port());
    // On a thread of its own, because Windows takes its time when a name server does not answer.
    let look = move || drop(tell.send(to.to_socket_addrs().map(|a| a.map(|a| a.ip()).collect::<Vec<_>>())));
    std::thread::Builder::new().name("web name".into()).spawn(look).map_err(|e| e.to_string())?;
    match all.recv_timeout(until.saturating_duration_since(Instant::now())) {
        Err(_) => Err(slow(host)),
        Ok(Err(_)) => Err(words(host, ERROR_WINHTTP_NAME_NOT_RESOLVED)),
        Ok(Ok(all)) if all.iter().any(|ip| !host.connects(*ip)) => Err(refused(host)),
        Ok(Ok(_)) => Ok(()),
    }
}

/// Plain words for what went wrong. `host` is named in the skin, so it is no secret.
fn words(host: &Host, code: u32) -> String {
    match code {
        ERROR_WINHTTP_NAME_NOT_RESOLVED => format!("{host} cannot be found. Is there a connection?"),
        ERROR_WINHTTP_CANNOT_CONNECT => format!("{host} does not answer"),
        ERROR_WINHTTP_TIMEOUT => slow(host),
        ERROR_WINHTTP_SECURE_FAILURE => format!("{host} cannot prove that it is the real one"),
        ERROR_WINHTTP_HEADER_SIZE_OVERFLOW | ERROR_WINHTTP_HEADER_COUNT_EXCEEDED => {
            format!("{host} says too much before its answer")
        }
        c => format!("The connection to {host} broke off (error {c})"),
    }
}

fn refused(host: &Host) -> String {
    match host.home() {
        true => format!("{host} is not where it should be"),
        false => format!("{host} leads to a device at home, and not to the internet, so it was not asked"),
    }
}

fn slow(host: &Host) -> String {
    format!("{host} takes longer than 10 seconds")
}

pub fn late(what: &str) -> String {
    format!("{what} takes too long")
}

fn code(e: windows::core::Error) -> u32 {
    e.code().0 as u32 & 0xffff
}

/// Ask for this address, or send it a form. `most`: bytes of an answer. `resolve`: where its name leads, only for tests.
pub fn ask(
    url: &Url,
    headers: &[(String, String)],
    form: Option<&str>,
    most: Most,
    until: Instant,
    resolve: Option<&str>,
) -> Result<Reply, String> {
    let host = &url.host;
    let name = resolve.unwrap_or(host.name());
    match proxy::way(host, until)? {
        Way::Straight => {
            look_up(host, name, until)?;
            go(url, headers, form, most, until, resolve, None)
        }
        Way::Through(proxies) => {
            // Whether it can be found here says nothing. That it leads home does.
            let soon = until.min(Instant::now() + LONGEST_LOOK);
            look_up(host, name, soon).or_else(|e| if e == refused(host) { Err(e) } else { Ok(()) })?;
            through(url, headers, form, most, until, &proxies)
        }
    }
}

/// Through one of these, with words that say so when it goes wrong.
pub fn through(
    url: &Url,
    headers: &[(String, String)],
    form: Option<&str>,
    most: Most,
    until: Instant,
    proxies: &str,
) -> Result<Reply, String> {
    let host = &url.host;
    let see = format!("See \"{PROXY_SETTING}\" in the settings of Reshell");
    match go(url, headers, form, most, until, None, Some(proxies)) {
        Ok(r) if r.status == PROXY_WANTS => {
            Err(format!("The proxy of Windows wants a name and a password, which Reshell never gives. {see}"))
        }
        // Whoever was looked for, it was the proxy.
        Err(e)
            if [ERROR_WINHTTP_NAME_NOT_RESOLVED, ERROR_WINHTTP_CANNOT_CONNECT]
                .iter()
                .any(|c| words(host, *c) == e) =>
        {
            Err(format!("The proxy of Windows does not answer. {see}"))
        }
        Err(e) => Err(format!("{e}. It was asked through the proxy of Windows. {see}")),
        good => good,
    }
}

/// The same without the first look. `proxies`: to go through, as Windows wants them.
pub fn go(
    url: &Url,
    headers: &[(String, String)],
    form: Option<&str>,
    most: Most,
    until: Instant,
    resolve: Option<&str>,
    proxies: Option<&str>,
) -> Result<Reply, String> {
    let host = &url.host;
    let failed = |e| words(host, code(e));
    let set = |h: &Handle, option: u32, to: &[u8]| {
        // SAFETY: the option copies what it is given.
        unsafe { WinHttpSetOption(Some(h.0), option, Some(to)) }.map_err(failed)
    };
    let way = if proxies.is_some() { WINHTTP_ACCESS_TYPE_NAMED_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY };
    let named = proxies.map(HSTRING::from);
    // SAFETY: all handles are checked, and closed when they go out of sight.
    let session = Handle::new(unsafe {
        WinHttpOpen(
            w!("Reshell"),
            way,
            named.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            PCWSTR::null(),
            WINHTTP_FLAG_ASYNC,
        )
    })?;
    // The time that counts is `until`. These only see to it that Windows gives up as well.
    unsafe { WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000) }.map_err(failed)?;
    // A host can have a number of the new kind at which nobody answers. Without this that costs two seconds.
    let _ = set(&session, WINHTTP_OPTION_IPV6_FAST_FALLBACK, &1u32.to_ne_bytes());
    let to = Handle::new(unsafe { WinHttpConnect(session.0, &HSTRING::from(host.name()), host.port(), 0) })?;
    let flags = if url.https { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    let path = HSTRING::from(url.path());
    let request = Handle::new(unsafe {
        let none = PCWSTR::null();
        WinHttpOpenRequest(
            to.0,
            if form.is_some() { w!("POST") } else { w!("GET") },
            &path,
            none,
            none,
            std::ptr::null(),
            flags,
        )
    })?;
    // Windows would use an open connection again, also one of another session, and then it does not say where that goes.
    let never = WINHTTP_DISABLE_COOKIES
        | WINHTTP_DISABLE_REDIRECTS
        | WINHTTP_DISABLE_AUTHENTICATION
        | WINHTTP_DISABLE_KEEP_ALIVE;
    set(&request, WINHTTP_OPTION_DISABLE_FEATURE, &never.to_ne_bytes())?;
    set(&request, WINHTTP_OPTION_AUTOLOGON_POLICY, &WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes())?;
    if url.https {
        // A server that wants to know the person by a certificate gets none.
        unsafe { WinHttpSetOption(Some(request.0), WINHTTP_OPTION_CLIENT_CERT_CONTEXT, None) }
            .map_err(failed)?;
    }
    // Some servers pack their answers whatever they are asked. The limit below counts what comes out.
    // Never "deflate": Windows gives up (E_ABORT) on the form of it that the standard names and Open-Meteo sends.
    let unpack = WINHTTP_DECOMPRESSION_FLAG_GZIP;
    let _ = set(&request, WINHTTP_OPTION_DECOMPRESSION, &unpack.to_ne_bytes());
    if let Some(name) = resolve {
        let name: Vec<u8> = name.encode_utf16().chain([0]).flat_map(u16::to_ne_bytes).collect();
        set(&request, WINHTTP_OPTION_RESOLUTION_HOSTNAME, &name)?;
    }
    let kind = form.map(|_| ("Content-Type".into(), "application/x-www-form-urlencoded".into()));
    for (name, value) in headers.iter().chain(&kind) {
        let line: Vec<u16> = format!("{name}: {value}\r\n").encode_utf16().collect();
        unsafe { WinHttpAddRequestHeaders(request.0, &line, WINHTTP_ADDREQ_FLAG_ADD) }.map_err(failed)?;
    }

    let (tell, steps) = channel();
    let closed = Arc::new(AtomicBool::new(false));
    let buffer = Arc::new(Buffer(std::cell::UnsafeCell::new([0; PIECE])));
    let sent = Arc::new(form.unwrap_or_default().as_bytes().to_vec());
    let ear = Ear {
        tell,
        host: host.clone(),
        through: proxies.is_some(),
        seen: AtomicBool::new(false),
        closed: closed.clone(),
        _buffer: buffer.clone(),
        _form: sent.clone(),
    };
    let ear = Box::into_raw(Box::new(ear));
    set(&request, WINHTTP_OPTION_CONTEXT_VALUE, &(ear as usize).to_ne_bytes()).inspect_err(|_| {
        // SAFETY: nobody else has heard of it.
        drop(unsafe { Box::from_raw(ear) });
    })?;
    // Each flag for what is to be told is the same number as the thing itself.
    let what = WINHTTP_CALLBACK_STATUS_CONNECTING_TO_SERVER
        | WINHTTP_CALLBACK_STATUS_CONNECTED_TO_SERVER
        | WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
        | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
        | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
        | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR
        | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING;
    // SAFETY: from here on `ear` belongs to the callback, which frees it with the request.
    unsafe { WinHttpSetStatusCallback(request.0, Some(heard), what, 0) };
    let request = {
        let h = request.0;
        std::mem::forget(request);
        Request(h, closed)
    };
    talk(&request, host, &steps, &buffer, form.map(|_| &sent[..]), most, until)
}

fn talk(
    request: &Request,
    host: &Host,
    steps: &Receiver<Step>,
    buffer: &Buffer,
    form: Option<&[u8]>,
    most: Most,
    until: Instant,
) -> Result<Reply, String> {
    let next = |began| next(host, steps, until, began);
    // SAFETY: the handle is open, because only a refusal closes it before the end, and that ends this function.
    // The form belongs to `ear` as well, so it is there for as long as the request.
    let (sent, long) = form.map_or((None, 0), |f| (Some(f.as_ptr().cast()), f.len() as u32));
    next(unsafe { WinHttpSendRequest(request.0, None, sent, long, long, 0) })?;
    next(unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) })?;
    let status = header(request, WINHTTP_QUERY_STATUS_CODE).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut reply = Reply {
        status,
        location: header(request, WINHTTP_QUERY_LOCATION),
        retry: header(request, WINHTTP_QUERY_RETRY_AFTER),
        body: vec![],
    };
    if (200..300).contains(&status) || form.is_some() {
        reply.body = body(request, host, steps, buffer, most.good, until)?;
    } else if (400..500).contains(&status) && most.no > 0 {
        let until = until.min(Instant::now() + LONGEST_NO);
        reply.body = body(request, host, steps, buffer, most.no, until).unwrap_or_default();
    }
    Ok(reply)
}

/// What comes after something that has begun.
fn next(
    host: &Host,
    steps: &Receiver<Step>,
    until: Instant,
    began: windows::core::Result<()>,
) -> Result<Step, String> {
    // When it was refused at once, that is why it did not begin.
    let step = match began {
        Ok(()) => steps.recv_timeout(until.saturating_duration_since(Instant::now())).ok(),
        Err(e) => Some(steps.try_recv().ok().unwrap_or(Step::Failed(code(e)))),
    };
    match step {
        None => Err(slow(host)),
        Some(Step::Failed(c)) => Err(words(host, c)),
        Some(Step::Refused) => Err(refused(host)),
        Some(s) => Ok(s),
    }
}

/// After a failure the request must not be used any more.
fn body(
    request: &Request,
    host: &Host,
    steps: &Receiver<Step>,
    buffer: &Buffer,
    most: usize,
    until: Instant,
) -> Result<Vec<u8>, String> {
    let mut all = vec![];
    loop {
        let into = buffer.0.get();
        // SAFETY: `ear` keeps the buffer until the request is closed, and nobody looks at it before the next step.
        let began = unsafe { WinHttpReadData(request.0, into.cast(), PIECE as u32, std::ptr::null_mut()) };
        let Step::Read(n) = next(host, steps, until, began)? else { return Err(words(host, 0)) };
        if n == 0 {
            return Ok(all);
        }
        if all.len() + n > most {
            return Err(format!("The answer of {host} is larger than {} MB", most >> 20));
        }
        // SAFETY: Windows has finished writing.
        all.extend_from_slice(unsafe { &(&*into)[..n.min(PIECE)] });
        if Instant::now() > until {
            return Err(slow(host));
        }
    }
}

fn header(request: &Request, which: u32) -> Option<String> {
    let mut text = [0u16; 4096];
    let mut bytes = size_of_val(&text) as u32;
    // SAFETY: as long as it says.
    unsafe {
        let into = Some(text.as_mut_ptr().cast());
        WinHttpQueryHeaders(request.0, which, PCWSTR::null(), into, &mut bytes, std::ptr::null_mut()).ok()?;
    }
    Some(String::from_utf16_lossy(&text[..bytes as usize / 2]))
}
