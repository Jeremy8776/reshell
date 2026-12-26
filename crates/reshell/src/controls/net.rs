//! The connection to the internet, and the radios for Wi-Fi and Bluetooth. Windows says when they change.
use super::{News, Same, latest, tell};
use reshell_skin::Network;
use std::sync::mpsc::{Receiver, Sender};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Foundation::TypedEventHandler;
use windows::Networking::Connectivity::{NetworkInformation, NetworkStatusChangedEventHandler};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo {
    Watch { network: bool, radios: bool },
    Switch { wifi: bool, on: bool },
    NetworkChanged,
    RadioChanged,
}

impl Same for Todo {
    fn same(&self, later: &Todo) -> bool {
        self == later
    }
}

fn network() -> Network {
    let none = || Network { name: String::new(), kind: "none" };
    let read = || -> Result<Network> {
        // An error as well when there is no connection.
        let p = NetworkInformation::GetInternetConnectionProfile()?;
        let kind = if p.IsWlanConnectionProfile()? {
            "wifi"
        } else if p.IsWwanConnectionProfile()? {
            "mobile"
        } else {
            // 6 is Ethernet in the list of the internet's own authority for numbers.
            match p.NetworkAdapter().and_then(|a| a.IanaInterfaceType()) {
                Ok(6) => "cable",
                _ => "other",
            }
        };
        Ok(Network { name: p.ProfileName()?.to_string(), kind })
    };
    read().unwrap_or_else(|_| none())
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
    while let Ok(first) = line.recv() {
        for t in latest(first, &line) {
            match t {
                Todo::Watch { network: net, radios: air } => {
                    if net && listening.is_none() {
                        let own = own.clone();
                        let changed = NetworkStatusChangedEventHandler::new(move |_| {
                            let _ = own.send(Todo::NetworkChanged);
                            Ok(())
                        });
                        listening = NetworkInformation::NetworkStatusChanged(&changed).ok();
                        tell(News::Network(network()));
                    } else if !net && let Some(number) = listening.take() {
                        let _ = NetworkInformation::RemoveNetworkStatusChanged(number);
                    }
                    if air && radios.is_none() {
                        let found = Radios::find(&own);
                        found.tell();
                        radios = Some(found);
                    } else if !air {
                        radios = None;
                    }
                }
                Todo::NetworkChanged if listening.is_some() => tell(News::Network(network())),
                Todo::NetworkChanged => {}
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
