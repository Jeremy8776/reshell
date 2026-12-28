//! Which numbers are out on the internet, and which are at home. What is neither, such as a number for tests, is refused
//! in both places.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// A number that a skin may write: this computer, or one of a home network.
pub fn at_home(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private()
}

/// Whether this is out on the internet, as the whole world sees it.
pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => public4(ip),
        IpAddr::V6(ip) => public6(ip),
    }
}

fn public4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let special = matches!(
        (a, b, c),
        (0 | 10 | 127 | 224..=255, ..)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 168, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (198, 18 | 19, _)
            | (198, 51, 100)
            | (203, 0, 113)
    );
    !special
}

fn public6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let inner = |a: u16, b: u16| {
        let ([a, b], [c, d]) = (a.to_be_bytes(), b.to_be_bytes());
        public4(Ipv4Addr::new(a, b, c, d))
    };
    match s {
        // An IPv4 number in other clothes: what counts is where it leads.
        [0x64, 0xff9b, 0, 0, 0, 0, a, b] => inner(a, b),
        [0x2002, a, b, ..] => inner(a, b),
        // Teredo, for documentation, and for tests of networks.
        [0x2001, 0..=0x1ff | 0xdb8, ..] => false,
        // Everything that has been given out is in here. ::1, fe80::, fc00::, ff00:: and ::ffff:1.2.3.4 are not.
        [a, ..] => a & 0xe000 == 0x2000,
    }
}
