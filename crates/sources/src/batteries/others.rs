//! What Charge leaves out, because it is about mice, headsets and controllers: keyboards, speakers and so on that are connected by
//! Bluetooth and have told Windows their level. Nobody is asked anything here.
use super::{Battery, Powered};
use charge::bluetooth::{Node, address};
use charge::find::{Found, plain};
use hidapi::HidApi;
use std::collections::BTreeMap;

pub fn others(api: &HidApi, nodes: &[Node], found: &[Found]) -> Vec<Battery> {
    let types = |at: &str| {
        let keys = api.device_list().filter(|d| (d.usage_page(), d.usage()) == (1, 6));
        keys.map(|d| address(&d.path().to_string_lossy())).any(|a| a.as_deref() == Some(at))
    };
    rest(nodes, found, types)
}

fn rest(nodes: &[Node], found: &[Found], types: impl Fn(&str) -> bool) -> Vec<Battery> {
    let mut devices: BTreeMap<String, Vec<&Node>> = BTreeMap::new();
    for n in nodes {
        if let Some(at) = address(&n.id) {
            devices.entry(at).or_default().push(n);
        }
    }
    let one = |(at, nodes): (String, Vec<&Node>)| {
        let id = format!("bt/{at}");
        let percent = nodes.iter().find_map(|n| n.percent)?;
        // One that is not connected only has an old level.
        let said: Vec<bool> = nodes.iter().filter_map(|n| n.connected).collect();
        if found.iter().any(|f| f.via == id) || !said.is_empty() && !said.contains(&true) {
            return None;
        }
        // Each thing that it can do has an entry with a longer name.
        let itself = nodes.iter().filter(|n| n.id.to_ascii_uppercase().contains("\\DEV_"));
        let name = itself.chain(&nodes).map(|n| &n.name).find(|n| !n.is_empty())?;
        let kind = if types(&at) { Powered::Keyboard } else { Powered::Other };
        let (rough, charging, away) = (false, false, false);
        Some(Battery { name: plain(name), id, kind, percent: Some(percent), rough, charging, away })
    };
    devices.into_iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(at: &str, name: &str, percent: Option<u8>, connected: Option<bool>) -> Node {
        let id = format!("BTHLE\\DEV_{at}\\7&1");
        Node { id, name: name.into(), percent, connected, ..Node::default() }
    }

    #[test]
    fn a_keyboard_and_a_speaker_but_nothing_twice_and_nothing_that_is_off() {
        let nodes = [
            node("A00000000001", "MX Keys", Some(70), Some(true)),
            node("A00000000002", "Speaker", Some(40), None),
            node("A00000000003", "Old phone", Some(10), Some(false)),
            node("A00000000004", "Watch", None, Some(true)),
        ];
        let all = rest(&nodes, &[], |at| at.ends_with('1'));
        let short: Vec<_> = all.iter().map(|b| (b.name.as_str(), b.kind, b.percent)).collect();
        assert_eq!(short, [("MX Keys", Powered::Keyboard, Some(70)), ("Speaker", Powered::Other, Some(40))]);
        let found = charge::find::Found {
            via: "bt/A00000000001".into(),
            kind: charge::Device::Mouse,
            name: String::new(),
            link: charge::find::Link::Bluetooth,
            sure: false,
            reading: charge::Reading::Away,
        };
        assert_eq!(rest(&nodes, &[found], |_| false).len(), 1);
    }
}
