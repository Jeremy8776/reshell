//! What a skin may ping, and how it says so. The rules are those of a [`Host`], without a port: a ping knows none.
//!
//! Invariants:
//! - A device at home is only ever named by its number, and is only ever that one device.
//! - A public name never leads home, whoever answers for it.
//! - Leave to ping something is no leave to get data from it. So the permission is written in another way, which no [`Host`]
//!   can be written in.
use crate::{HOME, Host, ip};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

/// Stands before it under `[permissions]`.
const WORD: &str = "ping ";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Target(Host);

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Target {
    /// As a skin names it: `192.168.1.1`, `example.org`, `1.1.1.1`.
    pub fn parse(s: &str) -> Result<Target, String> {
        let read = || {
            if s.contains(['/', '?', '#', '@', ':']) {
                return Err("write only its name or number, such as \"192.168.1.1\"".to_string());
            }
            let host = Host { name: s.into(), port: 443 };
            if let Ok(n) = s.parse::<Ipv4Addr>() {
                return match ip::at_home(n) || ip::public(n.into()) {
                    true => Ok(Target(host)),
                    false => Err("nothing has this number at home or on the internet".into()),
                };
            }
            if s.rsplit('.').next().is_some_and(|l| l != s && HOME.contains(&l)) {
                return Err("a device at home needs its number, such as \"192.168.1.1\"".into());
            }
            host.fits().map(|_| Target(host))
        };
        read().map_err(|why| format!("\"{s}\" cannot be pinged: {why}"))
    }

    /// How it stands under `[permissions]`, in the list `web`.
    pub fn permission(&self) -> String {
        format!("{WORD}{self}")
    }
    /// `None`: this is no leave to ping anything.
    pub fn permitted(s: &str) -> Option<Result<Target, String>> {
        s.strip_prefix(WORD).map(|t| Target::parse(t.trim_start()))
    }

    pub fn name(&self) -> &str {
        self.0.name()
    }
    /// This computer, or a device in the home network.
    pub fn home(&self) -> bool {
        self.this_computer() || self.name().parse().is_ok_and(ip::at_home)
    }
    pub fn this_computer(&self) -> bool {
        self.0.this_computer()
    }
    /// Whether the ping may go to this number.
    pub fn connects(&self, to: IpAddr) -> bool {
        self.0.connects(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_at_home_goes_by_its_number_and_everything_else_is_public() {
        for (good, home) in [
            ("192.168.1.1", true),
            ("10.0.0.138", true),
            ("127.0.0.1", true),
            ("localhost", true),
            ("1.1.1.1", false),
            ("example.org", false),
        ] {
            let t = Target::parse(good).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!((t.home(), t.name()), (home, good));
            assert_eq!(Target::permitted(&t.permission()), Some(Ok(t.clone())));
            assert!(Host::parse(&t.permission()).is_err(), "leave to ping is no leave to get data");
        }
        for (bad, why) in [
            ("192.168.1.1:80", "only its name or number"),
            ("https://example.org", "only its name or number"),
            ("router.local", "its number"),
            ("nas.home", "its number"),
            ("router", "full name"),
            ("169.254.1.1", "nothing has this number"),
            ("224.0.0.1", "nothing has this number"),
            ("255.255.255.255", "nothing has this number"),
            ("0.0.0.0", "nothing has this number"),
            ("2130706433", "full name"),
            ("0x7f.1", "full name"),
            ("Example.org", "small letters"),
            ("", "a name has letters"),
            ("a b.example", "a name has letters"),
            ("{user}.example.org", "a name has letters"),
        ] {
            let e = Target::parse(bad).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
        assert_eq!(Target::permitted("example.org"), None);
    }

    #[test]
    fn a_public_name_never_leads_home() {
        let of = |t: &str| Target::parse(t).unwrap();
        let ip = |t: &str| t.parse::<IpAddr>().unwrap();
        assert!(of("example.org").connects(ip("93.184.215.14")) && of("1.1.1.1").connects(ip("1.1.1.1")));
        for home in ["192.168.1.1", "127.0.0.1", "169.254.169.254", "10.1.1.1"] {
            assert!(!of("example.org").connects(ip(home)), "{home}");
        }
        assert!(of("192.168.1.1").connects(ip("192.168.1.1")));
        assert!(!of("192.168.1.1").connects(ip("192.168.1.2")), "only that one device");
        assert!(of("localhost").connects(ip("127.0.0.1")) && !of("localhost").connects(ip("192.168.1.1")));
    }
}
