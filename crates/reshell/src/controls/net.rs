//! The connection to the internet, and the radios for Wi-Fi and Bluetooth. Windows says when they change.
use super::address::address;
use super::{News, Same, latest, tell};
use reshell_skin::Network;
use std::sync::mpsc::{Receiver, Sender};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Foundation::TypedEventHandler;
use windows::Networking::Connectivity::{
    ConnectionProfile, NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo {
    Watch { network: bool, address: bool, radios: bool },
    Switch { wifi: bool, on: bool },
    NetworkChanged,
    RadioChanged,
}

impl Same for Todo {
    fn same(&self, later: &Todo) -> bool {
        self == later
    }
}

/// What kind of connection it is. `adapter` is its number in the list of the internet's own authority for numbers.
///
/// Without any connection Windows names one that reaches only this computer, such as Tailscale or the switch of
/// Hyper-V. So all but Wi-Fi and mobile, which are never made up, need the internet behind them.
fn kind(wifi: bool, mobile: bool, adapter: Option<u32>, internet: bool) -> &'static str {
    match (wifi, mobile, adapter) {
        (true, ..) => "wifi",
        (_, true, _) => "mobile",
        _ if !internet => "none",
        // Ethernet.
        (.., Some(6)) => "cable",
        _ => "other",
    }
}

/// The connection that is in use, and its kind.
pub(super) fn in_use() -> Option<(ConnectionProfile, &'static str)> {
    let read = || -> Result<_> {
        // An error as well when there is no connection.
        let p = NetworkInformation::GetInternetConnectionProfile()?;
        let adapter = p.NetworkAdapter().and_then(|a| a.IanaInterfaceType()).ok();
        let level = p.GetNetworkConnectivityLevel()?;
        let internet = level.0 >= NetworkConnectivityLevel::ConstrainedInternetAccess.0;
        let kind = kind(p.IsWlanConnectionProfile()?, p.IsWwanConnectionProfile()?, adapter, internet);
        Ok((p, kind))
    };
    read().ok().filter(|c| c.1 != "none")
}

fn network() -> Network {
    let named =
        |(p, kind): (ConnectionProfile, _)| Some(Network { name: p.ProfileName().ok()?.to_string(), kind });
    in_use().and_then(named).unwrap_or(Network { name: String::new(), kind: "none" })
}

/// The radios of this computer, with the number under which each tells its news.
struct Radios(Vec<(Radio, i64)>);

impl Radios {
    fn find(own: &Sender<Todo>) -> Radios {
        let all = Radio::GetRadiosAsync().and_then(|a| a.join());
        let with = |r: Radio| {
            let own = own.clone();
            let changed = TypedEventHandler::new(move |_, _| {
                let _ = own.send(Todo::RadioChanged);
                Ok(())
            });
            let number = r.StateChanged(&changed).unwrap_or(0);
            (r, number)
        };
        Radios(all.into_iter().flatten().map(with).collect())
    }
    fn of(&self, kind: RadioKind) -> impl Iterator<Item = &Radio> {
        self.0.iter().map(|r| &r.0).filter(move |r| r.Kind() == Ok(kind))
    }
    /// `None` when there is no such radio.
    fn on(&self, kind: RadioKind) -> Option<bool> {
        self.of(kind).filter_map(|r| r.State().ok()).map(|s| s == RadioState::On).reduce(|a, b| a || b)
    }
    fn tell(&self) {
        tell(News::Radios { wifi: self.on(RadioKind::WiFi), bluetooth: self.on(RadioKind::Bluetooth) });
    }
    fn switch(&self, wifi: bool, on: bool) {
        let kind = if wifi { RadioKind::WiFi } else { RadioKind::Bluetooth };
        let to = if on { RadioState::On } else { RadioState::Off };
        for r in self.of(kind) {
            // Windows may refuse, for example in flight mode.
            let _ = r.SetStateAsync(to).and_then(|a| a.join());
        }
        self.tell();
    }
}

impl Drop for Radios {
    fn drop(&mut self) {
        for (r, number) in &self.0 {
            let _ = r.RemoveStateChanged(*number);
        }
    }
}

pub fn work(line: Receiver<Todo>, own: Sender<Todo>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (mut listening, mut radios): (Option<i64>, Option<Radios>) = (None, None);
    // Who wants to know: the name of the connection, and the numbers in it.
    let mut wanted = (false, false);
    let say = |(network, address): (bool, bool)| {
        if network {
            tell(News::Network(self::network()));
        }
        if address {
            tell(News::Address(self::address()));
        }
    };
    while let Ok(first) = line.recv() {
        for t in latest(first, &line) {
            match t {
                Todo::Watch { network, address, radios: air } => {
                    let net = network || address;
                    let new = (network && !wanted.0, address && !wanted.1);
                    wanted = (network, address);
                    if net && listening.is_none() {
                        let own = own.clone();
                        let changed = NetworkStatusChangedEventHandler::new(move |_| {
                            let _ = own.send(Todo::NetworkChanged);
                            Ok(())
                        });
                        listening = NetworkInformation::NetworkStatusChanged(&changed).ok();
                    } else if !net && let Some(number) = listening.take() {
                        let _ = NetworkInformation::RemoveNetworkStatusChanged(number);
                    }
                    say(new);
                    if air && radios.is_none() {
                        let found = Radios::find(&own);
                        found.tell();
                        radios = Some(found);
                    } else if !air {
                        radios = None;
                    }
                }
                Todo::NetworkChanged => say(wanted),
                Todo::RadioChanged => radios.iter().for_each(Radios::tell),
                Todo::Switch { wifi, on } => match &radios {
                    Some(r) => r.switch(wifi, on),
                    None => Radios::find(&own).switch(wifi, on),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_that_ends_in_this_computer_is_none() {
        // Tailscale and the switch of Hyper-V while the Wi-Fi is off, as Windows says it.
        assert_eq!([kind(false, false, Some(53), false), kind(false, false, Some(6), false)], ["none"; 2]);
        assert_eq!(kind(false, false, Some(6), true), "cable");
        assert_eq!([kind(false, false, Some(53), true), kind(false, false, None, true)], ["other"; 2]);
        // Wi-Fi is Wi-Fi, also while the router has no internet.
        assert_eq!([kind(true, false, Some(71), false), kind(true, false, Some(71), true)], ["wifi"; 2]);
        assert_eq!(kind(false, true, Some(243), false), "mobile");
    }

    /// Needs a radio. Switches those on that are on already, and none off.
    #[test]
    #[ignore]
    fn radios_that_are_on_stay_on() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let all = Radios::find(&std::sync::mpsc::channel().0);
        for (r, _) in all.0.iter().filter(|r| r.0.State() == Ok(RadioState::On)) {
            println!("{:?}: {:?}", r.Kind(), r.SetStateAsync(RadioState::On).and_then(|a| a.join()));
            assert_eq!(r.State(), Ok(RadioState::On));
        }
    }
}
