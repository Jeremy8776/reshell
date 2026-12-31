//! The numbers of this computer in the network that it is connected to. They come from Windows itself: nobody outside is asked,
//! so the number that the internet sees is not among them.
use super::net::in_use;
use reshell_skin::Address;
use std::net::{IpAddr, Ipv6Addr};
use windows::Networking::Connectivity::NetworkInformation;
use windows::core::Result;

/// Dashes without a connection.
pub fn address() -> Address {
    all().map(chosen).unwrap_or_default()
}

/// All that the adapter of the connection in use has.
fn all() -> Result<Vec<IpAddr>> {
    let Some((profile, _)) = in_use() else { return Ok(vec![]) };
    let adapter = profile.NetworkAdapter()?.NetworkAdapterId()?;
    let mut out = vec![];
    for h in NetworkInformation::GetHostNames()? {
        // Names have no such information, and an error for it.
        let its = h.IPInformation().and_then(|i| i.NetworkAdapter()).and_then(|a| a.NetworkAdapterId());
        if its == Ok(adapter) {
            let name = h.CanonicalName()?.to_string();
            // The part after % says which adapter it belongs to.
            out.extend(name.split('%').next().and_then(|n| n.parse::<IpAddr>().ok()));
        }
    }
    Ok(out)
}

/// One that only means something on one cable says nothing to anybody else.
fn reach(ip: &Ipv6Addr) -> Option<u8> {
    match ip.segments()[0] {
        n if n & 0xe000 == 0x2000 => Some(0),
        n if n & 0xfe00 == 0xfc00 => Some(1),
        _ => None,
    }
}

fn chosen(all: Vec<IpAddr>) -> Address {
    let v4 = all.iter().find_map(|ip| match ip {
        IpAddr::V4(ip) if !ip.is_link_local() && !ip.is_loopback() => Some(ip.to_string()),
        _ => None,
    });
    let six = all.iter().filter_map(|ip| match ip {
        IpAddr::V6(ip) => Some((reach(ip)?, ip)),
        _ => None,
    });
    Address { v4, v6: six.min_by_key(|s| s.0).map(|s| s.1.to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_that_others_can_use_is_chosen() {
        let of = |all: &[&str]| {
            let a = chosen(all.iter().map(|a| a.parse().unwrap()).collect());
            (a.v4.unwrap_or_default(), a.v6.unwrap_or_default())
        };
        assert_eq!(
            of(&["fe80::1", "fd00::5", "2a01:db8::5", "169.254.3.4", "192.168.1.5"]),
            ("192.168.1.5".into(), "2a01:db8::5".into())
        );
        assert_eq!(of(&["fd00::5", "fe80::1"]), (String::new(), "fd00::5".into()));
        assert_eq!(of(&["fe80::1", "169.254.3.4"]), Default::default());
        assert_eq!(of(&[]), Default::default());
    }

    #[test]
    fn asking_windows_does_not_fail() {
        // There may be no network where this runs.
        let a = address();
        assert!(a.v4.is_none_or(|a| a.parse::<std::net::Ipv4Addr>().is_ok()));
    }
}
