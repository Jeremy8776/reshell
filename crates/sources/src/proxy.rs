//! Whether the way to a host leads through a proxy, as Windows is told: by an address, by a script, or by looking for one in
//! the network. Reshell takes that way only when the person has switched it on.
//!
//! Invariants:
//! - Without the setting nothing goes through a proxy, and nothing goes past one that is there either.
//! - A device at home is always asked straight. A proxy never gets to hear of one.
//! - A script of the network sees the host and nothing of the path. When it cannot be read, nothing goes out, because
//!   going straight would be against what it is there for.
//! - No name and no password is ever given to a proxy or to whoever has the script. See also `wire`.
use crate::wire::late;
use reshell_address::Host;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR, w};

/// What the setting is called in the control panel. Messages name it.
pub const PROXY_SETTING: &str = "Use the proxy of Windows";

static USED: AtomicBool = AtomicBool::new(false);

/// The person has switched it on or off. It counts from the next question on.
pub fn use_proxy(on: bool) {
    USED.store(on, SeqCst);
}

/// For a script, or for looking for one.
const LONGEST: Duration = Duration::from_secs(4);
/// Most networks have no proxy that tells about itself, and it takes a while to find that out.
const NONE_FOR: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Straight,
    /// One or more, as Windows wants them. The next one counts when one does not answer.
    Through(String),
}

/// What Windows is told.
#[derive(Clone, Debug, Default, PartialEq)]
struct Told {
    look: bool,
    script: Option<String>,
    list: Option<String>,
    past: String,
}

/// How Windows finds out by itself.
#[derive(Clone, Debug, PartialEq)]
enum How {
    Look,
    Script(String),
}

/// The way to this host now.
pub fn way(host: &Host, until: Instant) -> Result<Way, String> {
    if host.home() {
        return Ok(Way::Straight);
    }
    find(&told(), USED.load(SeqCst), host, &|how| ask(how, host, until))
}

/// `ask`: what comes out of a script. `Ok(None)`: there is none.
fn find(
    told: &Told,
    used: bool,
    host: &Host,
    ask: &dyn Fn(How) -> Result<Option<Way>, String>,
) -> Result<Way, String> {
    if !used {
        // Windows looks for a proxy in every network unless somebody says otherwise, so that alone means nothing.
        return match (&told.script, &told.list) {
            (None, None) => Ok(Way::Straight),
            _ => Err(format!(
                "Windows is set to go online through a proxy. Switch on \"{PROXY_SETTING}\" in the settings of Reshell to use it"
            )),
        };
    }
    if told.look {
        match ask(How::Look) {
            Ok(Some(w)) => return Ok(w),
            // There may be one, and nothing goes past it. What else Windows names is as good.
            Err(e) if told.script.is_none() && told.list.is_none() => return Err(e),
            _ => {}
        }
    }
    if let Some(script) = &told.script {
        return Ok(ask(How::Script(script.clone()))?.unwrap_or(Way::Straight));
    }
    match &told.list {
        Some(list) if !is_past(&told.past, host) => listed(list),
        _ => Ok(Way::Straight),
    }
}

/// The ones for encrypted pages, because everything outside the home is one. As in "proxy:8080", or "http=a:80;https=b:81".
fn listed(list: &str) -> Result<Way, String> {
    let all: Vec<&str> = list.split([';', ' ', '\t', '\r', '\n']).filter(|p| !p.is_empty()).collect();
    let its = all.iter().filter_map(|p| match p.split_once('=') {
        Some((kind, p)) => kind.eq_ignore_ascii_case("https").then_some(p),
        None => Some(p),
    });
    let mut good = vec![];
    for p in its {
        let plain = p.strip_prefix("http://").unwrap_or(p).trim_end_matches('/');
        // Nothing with a name and a password in it, and nothing that Windows could read as something else.
        let fits = |c: char| c.is_ascii_alphanumeric() || ".-_:[]".contains(c);
        if plain.is_empty() || plain.len() > 260 || !plain.chars().all(fits) {
            return Err(format!("Windows names a proxy that Reshell cannot use. See \"{PROXY_SETTING}\""));
        }
        good.push(plain);
    }
    match &good[..] {
        [] if all.iter().any(|p| p.to_ascii_lowercase().starts_with("socks")) => {
            Err("Windows is set to go online through a SOCKS proxy, which Reshell cannot do".into())
        }
        // Only for pages without encryption.
        [] => Ok(Way::Straight),
        good => Ok(Way::Through(good.join(";"))),
    }
}

/// Whether this host is in the list of those that are asked without the proxy.
fn is_past(past: &str, host: &Host) -> bool {
    past.split([';', ' ', '\t', '\r', '\n']).filter(|p| !p.is_empty() && !p.starts_with('<')).any(|p| {
        let p = p.to_ascii_lowercase();
        let p = p.strip_prefix("https://").unwrap_or(&p);
        match p.rsplit_once(':') {
            Some((p, port)) => port.parse() == Ok(host.port()) && fits(p, host.name()),
            None => fits(p, host.name()),
        }
    })
}

/// `*` stands for anything.
fn fits(pattern: &str, name: &str) -> bool {
    let Some((first, rest)) = pattern.split_once('*') else { return pattern == name };
    let Some(mut left) = name.strip_prefix(first) else { return false };
    let mut pieces: Vec<&str> = rest.split('*').collect();
    let last = pieces.pop().unwrap_or("");
    for p in pieces {
        match left.find(p) {
            Some(at) => left = &left[at + p.len()..],
            None => return false,
        }
    }
    left.ends_with(last)
}

/// A text that Windows made for us, which is freed here.
fn taken(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: Windows ends it with a zero, and nobody else has it.
    let text = unsafe { p.to_string() }.unwrap_or_default();
    let _ = unsafe { GlobalFree(Some(HGLOBAL(p.0.cast()))) };
    Some(text).filter(|t| !t.trim().is_empty())
}

fn told() -> Told {
    let mut c = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
    // SAFETY: the texts in it belong to us, and are freed in `taken`.
    if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut c) }.is_err() {
        return Told::default();
    }
    Told {
        look: c.fAutoDetect.as_bool(),
        script: taken(c.lpszAutoConfigUrl),
        list: taken(c.lpszProxy),
        past: taken(c.lpszProxyBypass).unwrap_or_default(),
    }
}

/// When nothing was found the last time.
static NOTHING: Mutex<Option<Instant>> = Mutex::new(None);

fn ask(how: How, host: &Host, until: Instant) -> Result<Option<Way>, String> {
    let look = how == How::Look;
    let mut nothing = NOTHING.lock().unwrap_or_else(|e| e.into_inner());
    if look && nothing.is_some_and(|t| t.elapsed() < NONE_FOR) {
        return Ok(None);
    }
    // Only one looks at a time. The others wait for what it finds.
    if !look {
        drop(nothing);
        return answer(how, host, until);
    }
    let got = answer(how, host, until);
    match got {
        Ok(Some(_)) => *nothing = None,
        Ok(None) => *nothing = Some(Instant::now()),
        // That says nothing about the network.
        Err(_) => {}
    }
    got
}

/// On a thread of its own, because Windows cannot be told to give up.
fn answer(how: How, host: &Host, until: Instant) -> Result<Option<Way>, String> {
    let (tell, all) = channel();
    let to = HSTRING::from(format!("https://{}:{}/", host.name(), host.port()));
    let ask = move || {
        let got = run(&how, &to);
        let none = how == How::Look && got == Ok(None);
        // Nobody waits for it any more, and it is still good to know for the next one.
        if tell.send(got).is_err() && none {
            *NOTHING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
    };
    std::thread::Builder::new().name("web proxy".into()).spawn(ask).map_err(|e| e.to_string())?;
    let left = until.saturating_duration_since(Instant::now()).min(LONGEST);
    all.recv_timeout(left).unwrap_or_else(|_| Err(late("The script for the proxy of Windows")))
}

/// What Windows says when no proxy is announced in the network.
fn nobody() -> HRESULT {
    HRESULT::from_win32(ERROR_WINHTTP_AUTODETECTION_FAILED)
}

fn run(how: &How, to: &HSTRING) -> Result<Option<Way>, String> {
    let none = PCWSTR::null();
    // SAFETY: the session is closed below, and every text is freed once.
    unsafe {
        let session = WinHttpOpen(w!("Reshell"), WINHTTP_ACCESS_TYPE_NO_PROXY, none, none, 0);
        if session.is_null() {
            return Err(windows::core::Error::from_thread().message());
        }
        let script = HSTRING::from(if let How::Script(s) = how { s } else { "" });
        let mut o = match how {
            How::Look => WINHTTP_AUTOPROXY_OPTIONS {
                dwFlags: WINHTTP_AUTOPROXY_AUTO_DETECT,
                dwAutoDetectFlags: WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A,
                ..Default::default()
            },
            How::Script(_) => WINHTTP_AUTOPROXY_OPTIONS {
                dwFlags: WINHTTP_AUTOPROXY_CONFIG_URL,
                lpszAutoConfigUrl: PCWSTR(script.as_ptr()),
                ..Default::default()
            },
        };
        // Whoever has the script gets no sign-in either.
        o.fAutoLogonIfChallenged = false.into();
        let mut found = WINHTTP_PROXY_INFO::default();
        let done = WinHttpGetProxyForUrl(session, to, &mut o, &mut found);
        let _ = WinHttpCloseHandle(session);
        let (list, _) = (taken(found.lpszProxy), taken(found.lpszProxyBypass));
        match (done, list) {
            (Err(e), _) if *how == How::Look && e.code() == nobody() => Ok(None),
            (Err(_), _) => Err("The script for the proxy of Windows cannot be read".into()),
            (Ok(()), Some(list)) if found.dwAccessType == WINHTTP_ACCESS_TYPE_NAMED_PROXY => {
                listed(&list).map(Some)
            }
            (Ok(()), _) => Ok(Some(Way::Straight)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(s: &str) -> Host {
        Host::parse(s).unwrap()
    }
    fn through(p: &str) -> Way {
        Way::Through(p.into())
    }

    #[test]
    fn nothing_goes_through_a_proxy_before_the_person_says_so() {
        let never = |_: How| -> Result<Option<Way>, String> { panic!("nobody is asked") };
        let h = host("a.example");
        assert_eq!(find(&Told { look: true, ..Told::default() }, false, &h, &never), Ok(Way::Straight));
        let list = Told { list: Some("p:80".into()), ..Told::default() };
        let script = Told { script: Some("http://p/x.pac".into()), ..Told::default() };
        for t in [&list, &script] {
            let e = find(t, false, &h, &never).unwrap_err();
            assert!(e.contains(PROXY_SETTING) && e.contains("in the settings"), "{e}");
        }
        assert_eq!(find(&list, true, &h, &never), Ok(through("p:80")));
        // One at home is never told to a proxy, whatever Windows says.
        assert_eq!(way(&host("192.168.1.5:80"), Instant::now()), Ok(Way::Straight));
        assert_eq!(way(&host("localhost:80"), Instant::now()), Ok(Way::Straight));
    }

    #[test]
    fn a_script_counts_more_than_a_list() {
        let all =
            Told { look: true, script: Some("s".into()), list: Some("l:1".into()), past: String::new() };
        let h = host("a.example");
        let of = |look: Result<Option<Way>, String>, script: Result<Option<Way>, String>| {
            find(&all, true, &h, &|how| if how == How::Look { look.clone() } else { script.clone() })
        };
        assert_eq!(of(Ok(Some(through("a:1"))), Err("x".into())), Ok(through("a:1")));
        assert_eq!(of(Ok(None), Ok(Some(through("b:1")))), Ok(through("b:1")));
        assert_eq!(of(Err("x".into()), Ok(Some(Way::Straight))), Ok(Way::Straight));
        // One that is broken is no reason to go past the proxy.
        assert_eq!(of(Ok(None), Err("broken".into())), Err("broken".into()));
        // The network may have one, and nobody could say which.
        let look = Told { look: true, ..Told::default() };
        assert_eq!(find(&look, true, &h, &|_| Err("late".into())), Err("late".into()));
        assert_eq!(find(&look, true, &h, &|_| Ok(None)), Ok(Way::Straight));
    }

    #[test]
    fn a_list_names_the_one_for_encrypted_pages() {
        for (list, way) in [
            ("p.corp.example:8080", through("p.corp.example:8080")),
            ("http=a:1;https=b:2;socks=c:3", through("b:2")),
            ("https=http://b:2/ d:4", through("b:2;d:4")),
            ("http=a:1", Way::Straight),
            ("[::1]:80", through("[::1]:80")),
        ] {
            assert_eq!(listed(list), Ok(way), "{list}");
        }
        for bad in ["socks=c:3", "me:pw@p:80", "https=https://p", "p/x", "p\"", "https="] {
            let e = listed(bad).expect_err(bad);
            assert!(!e.contains("pw"), "{e}");
        }
    }

    #[test]
    fn some_hosts_go_past_it() {
        let h = host("api.a.example");
        for yes in [
            "api.a.example",
            "x;*.a.example",
            "<local> API.*",
            "*",
            "https://api.a.example",
            "*.example:443",
            "a*.*.ex*le",
        ] {
            assert!(is_past(yes, &h), "{yes}");
        }
        for no in [
            "",
            "<local>",
            "a.example",
            "*.b.example",
            "api.a.example:80",
            "http://api.a.example",
            "*api",
            "api.a.example.*",
        ] {
            assert!(!is_past(no, &h), "{no}");
        }
    }

    #[test]
    fn a_script_is_run_by_windows() {
        use crate::fetch::server::{Server, ok};
        let s = Server::new(|_, _| {
            ok(
                "function FindProxyForURL(url, host) { return host == 'a.example' ? 'PROXY p.example:81' : 'DIRECT'; }",
            )
        });
        let of = |h: &str| answer(How::Script(format!("{}/x.pac", s.at)), &host(h), Instant::now() + LONGEST);
        // Windows may be told not to run scripts, and then it says so. It never guesses.
        match of("a.example") {
            Ok(way) => {
                assert_eq!(way, Some(through("p.example:81")));
                assert_eq!(of("b.example"), Ok(Some(Way::Straight)));
            }
            Err(e) => assert!(e.contains("script"), "{e}"),
        }
        assert!(s.asked().iter().all(|q| !q.contains("Authorization")));
    }
}
