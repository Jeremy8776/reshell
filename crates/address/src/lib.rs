//! Which web addresses a skin may name, and what may be behind them. The skin format checks with this what is written,
//! and the crate `sources` checks with the very same what really answers, so there is one set of rules.
//!
//! Invariants:
//! - A [`Host`] is either public or at home, and that shows in how it is written. Home is `localhost` or a number of a
//!   home network, always with its port. Everything else is public.
//! - Only home may do without encryption.
//! - [`Host::connects`] says whether a connection may go to this number. A public name never leads home, whoever answers
//!   for it, and a device at home is only ever that one device.
mod ip;
mod ping;

pub use ping::Target;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

/// In one address. Browsers and servers stop at about the same.
pub const LONGEST: usize = 2000;

/// The endings of names that only mean something in one home.
const HOME: [&str; 7] = ["local", "localhost", "lan", "home", "internal", "intranet", "arpa"];

/// Something that answers: a name or number, and a port.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Host {
    name: String,
    port: u16,
}

impl fmt::Display for Host {
    /// As it is written in a skin.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.port {
            443 if !self.home() => f.write_str(&self.name),
            p => write!(f, "{}:{p}", self.name),
        }
    }
}

impl Host {
    /// As a skin names it: `api.example.org`, `localhost:8085`, `192.168.1.5:80`.
    pub fn parse(s: &str) -> Result<Host, String> {
        Host::read(s).map_err(|why| format!("\"{s}\" is not a web host: {why}"))
    }

    /// The message does not have the name in it.
    fn read(s: &str) -> Result<Host, String> {
        let wrong = |why: &str| Err(why.to_string());
        if s.contains("//") || s.contains(['/', '?', '#', '@']) {
            return wrong("write only its name, such as \"api.example.org\"");
        }
        let (name, port) = match s.split_once(':') {
            None => (s, None),
            Some((name, port)) => match number(port) {
                Some(p) => (name, Some(p)),
                None => return wrong("after the : comes one port from 1 to 65535"),
            },
        };
        let host = Host { name: name.into(), port: port.unwrap_or(443) };
        host.fits()?;
        if host.home() && port.is_none() {
            return wrong("this computer and devices at home need their port, such as \"localhost:8085\"");
        }
        Ok(host)
    }

    fn fits(&self) -> Result<(), String> {
        let n = &self.name;
        if n == "localhost" {
            return Ok(());
        }
        if let Ok(ip) = n.parse::<Ipv4Addr>() {
            return match ip::at_home(ip) {
                true => Ok(()),
                false => Err("a number is only for devices at home, such as \"192.168.1.5:80\"".into()),
            };
        }
        let good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        let label = |l: &str| {
            (1..=63).contains(&l.len()) && l.chars().all(good) && !l.starts_with('-') && !l.ends_with('-')
        };
        if n.chars().any(|c| c.is_ascii_uppercase()) {
            return Err("write it in small letters".into());
        }
        if n.len() > 253 || !n.split('.').all(label) {
            return Err("a name has letters from a to z, digits and - between its points".into());
        }
        let last = n.rsplit('.').next().unwrap_or("");
        // Windows reads 2130706433 and 0x7f.1 as numbers, and so does everybody else.
        if last == n || !last.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Err("write its full name, such as \"api.example.org\"".into());
        }
        if HOME.contains(&last) {
            return Err("a device at home needs its number and port, such as \"192.168.1.5:80\"".into());
        }
        Ok(())
    }

    /// This computer, or a device in the home network.
    pub fn home(&self) -> bool {
        self.this_computer() || self.name.parse::<Ipv4Addr>().is_ok()
    }
    pub fn this_computer(&self) -> bool {
        // A name can begin with 127. too, and be anywhere.
        self.name == "localhost" || self.name.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Whether what answers for this host may be at this number.
    pub fn connects(&self, to: IpAddr) -> bool {
        match (&self.name[..], self.name.parse::<Ipv4Addr>()) {
            ("localhost", _) => to.is_loopback(),
            (_, Ok(ip)) => to == IpAddr::V4(ip),
            _ => ip::public(to),
        }
    }
}

fn number(port: &str) -> Option<u16> {
    let digits = !port.is_empty() && port.len() <= 5 && port.bytes().all(|b| b.is_ascii_digit());
    port.parse().ok().filter(|p| digits && *p > 0)
}

/// A whole web address that may be asked, or opened in the browser.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Url {
    pub https: bool,
    pub host: Host,
    /// Path and query, from the first `/` on.
    path: String,
    /// With its `#`. Only for the browser.
    mark: String,
}

/// An address can have a key in it, so nothing but the host gets into messages.
impl fmt::Debug for Url {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "an address at {}", self.host)
    }
}

impl Url {
    /// The message never has the address in it.
    pub fn parse(s: &str) -> Result<Url, String> {
        if s.len() > LONGEST {
            return Err(format!("the address is longer than {LONGEST} characters"));
        }
        if s.contains(|c: char| c.is_control() || c.is_whitespace() || "\\\"<>^`{|}".contains(c)) {
            return Err("there is something in the address that does not belong in one".into());
        }
        let scheme = |w: &str| s.get(..w.len()).filter(|b| b.eq_ignore_ascii_case(w)).map(|_| &s[w.len()..]);
        let (https, rest) = match (scheme("https://"), scheme("http://")) {
            (Some(r), _) => (true, r),
            (_, Some(r)) => (false, r),
            _ => return Err("an address begins with https://".into()),
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (who, more) = rest.split_at(end);
        if who.contains('@') {
            return Err("an address cannot have a name or a password before its host".into());
        }
        let who = who.to_ascii_lowercase();
        let host = Host::read(&match who.contains(':') {
            true => who,
            false => format!("{who}:{}", if https { 443 } else { 80 }),
        })?;
        if !https && !host.home() {
            return Err("only this computer and devices at home can do without https".into());
        }
        let (path, mark) = more.split_at(more.find('#').unwrap_or(more.len()));
        let path = if path.starts_with('/') { path.into() } else { format!("/{path}") };
        Ok(Url { https, host, path: plain(&path), mark: plain(mark) })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// For the browser.
    pub fn whole(&self) -> String {
        let scheme = if self.https { "https" } else { "http" };
        let port = if self.host.port == if self.https { 443 } else { 80 } {
            String::new()
        } else {
            format!(":{}", self.host.port)
        };
        format!("{scheme}://{}{port}{}{}", self.host.name, self.path, self.mark)
    }

    /// Where an answer from this address sends us on to.
    pub fn join(&self, to: &str) -> Result<Url, String> {
        let to = to.trim_matches(' ');
        let first = &to[..to.find(['/', '?', '#']).unwrap_or(to.len())];
        if first.contains(':') {
            return Url::parse(to);
        }
        let scheme = if self.https { "https:" } else { "http:" };
        if to.starts_with("//") {
            return Url::parse(&format!("{scheme}{to}"));
        }
        let before = self.path.split('?').next().unwrap_or("/");
        let path = match to.as_bytes().first() {
            Some(b'/') => to.into(),
            Some(b'?') => format!("{before}{to}"),
            None | Some(b'#') => format!("{}{to}", self.path),
            _ => format!("{}{to}", &before[..=before.rfind('/').unwrap_or(0)]),
        };
        let (path, rest) = path.split_at(path.find(['?', '#']).unwrap_or(path.len()));
        Url::parse(&format!("{scheme}//{}:{}{}{rest}", self.host.name, self.host.port, without_dots(path)))
    }
}

/// `/a/./b/../c` is `/a/c`.
fn without_dots(path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    let last = path.split('/').count() - 1;
    for (i, piece) in path.split('/').enumerate().skip(1) {
        match piece {
            "." | ".." => {
                if piece == ".." {
                    out.pop();
                }
                if i == last {
                    out.push("");
                }
            }
            p => out.push(p),
        }
    }
    format!("/{}", out.join("/"))
}

/// Letters of other languages, as servers want them.
fn plain(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii() { c.to_string() } else { escaped(&c.to_string()) }).collect()
}

/// A text as a piece of an address, where nothing in it has a meaning of its own.
pub fn escaped(s: &str) -> String {
    let one = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
        b => format!("%{b:02X}"),
    };
    s.bytes().map(one).collect()
}

#[cfg(test)]
mod tests;
