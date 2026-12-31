//! Signing in at a service, on the page with the connections: which services there are, what has to be done before the first
//! time, and waiting for the browser. What a service is stands in its description, and `reshell_sources` does the talking.
//!
//! Invariants:
//! - One sign-in at a time. A new one stops the one before.
//! - The client that the person gives to Reshell comes from a file or the clipboard, and is never shown.
use super::connect_page::FIELD;
use super::dialog::choose_file;
use super::facts::text;
use crate::app::App;
use crate::clipboard;
use crate::events::{Event, post};
use crate::items::Items;
use crate::sources::News;
use crate::words::{self, say};
use reshell_service::{Client, Grant, Service};
use reshell_skin::{Record, Val};
use reshell_sources::{SigningIn, client_in, sign_in, withdraw};
use std::sync::Arc;

pub const ORDERS: [&str; 8] = [
    "sign_in",
    "sign_again",
    "sign_register",
    "sign_file",
    "sign_paste",
    "sign_open",
    "sign_other",
    "sign_cancel",
];
/// No client has a name or a secret that is longer.
const LONGEST: usize = 512;

/// What is being done, for one service.
#[derive(Debug)]
struct At {
    service: Arc<Service>,
    /// The connection that gets a new key. Otherwise it will be a new one.
    again: Option<u32>,
    step: Step,
}

#[derive(Debug)]
enum Step {
    /// Reshell needs a client first. The name of one, when only its secret is missing.
    Client(Option<Name>),
    Waiting(SigningIn),
}

struct Name(String);
impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a client")
    }
}

#[derive(Debug, Default)]
pub struct Sign {
    /// Of the last sign-in. An answer to an older one counts for nothing.
    number: u32,
    at: Option<At>,
}

pub fn values(all: &Items, sign: &Sign) -> Record {
    let one = |s: &Arc<Service>| Record::from([("id".into(), text(&s.id)), ("name".into(), text(&s.name))]);
    let at = sign.at.as_ref();
    let get = |f: fn(&Service) -> &str| text(at.map_or("", |a| f(&a.service)));
    let client = at.and_then(|a| if let Step::Client(name) = &a.step { Some(name.is_some()) } else { None });
    Record::from([
        ("services".into(), Val::List(all.services.all.iter().map(one).collect())),
        ("service_wrong".into(), text(words::of(all.services.wrong.as_deref().unwrap_or_default()))),
        ("sign_name".into(), get(|s| &s.name)),
        ("sign_about".into(), text(at.map_or(String::new(), |a| words::of(&a.service.about)))),
        ("sign_page".into(), Val::Flag(at.is_some_and(|a| a.service.register.is_some()))),
        ("sign_client".into(), Val::Flag(client.is_some())),
        ("sign_waits".into(), Val::Flag(at.is_some() && client.is_none())),
        (
            "sign_paste".into(),
            text(if client == Some(true) { say!("Paste its secret") } else { say!("Paste its client ID") }),
        ),
    ])
}

/// The name of a client, or its secret, as somebody has copied it.
fn copied(t: &str) -> Result<String, String> {
    let t = t.trim();
    match !t.is_empty() && t.len() <= LONGEST && t.bytes().all(|b| b.is_ascii_graphic()) {
        true => Ok(t.into()),
        false => Err(say!("What you have copied is no client ID and no secret.")),
    }
}

impl App {
    /// `id`: of the entry whose button it was.
    pub(super) fn obey_sign(&mut self, order: &str, id: Option<String>) -> Result<(), String> {
        match order {
            "sign_in" => {
                let service = id.and_then(|id| self.hub.sources.items.services.get(&id).cloned());
                self.hub.sources.items.connected.room()?;
                service.map_or(Ok(()), |s| self.begin(s, None))
            }
            "sign_again" => {
                let number = id.and_then(|id| id.parse::<u32>().ok());
                let all = &self.hub.sources.items;
                let one = all.connected.all.iter().find(|c| Some(c.number) == number);
                let service = one.and_then(|c| all.sign_again(c)).cloned();
                service.map_or(Ok(()), |s| self.begin(s, number))
            }
            "sign_register" => {
                let page = self.sign.at.as_ref().and_then(|a| a.service.register.as_ref()).map(|p| p.whole());
                page.into_iter().for_each(|p| self.browse_to(&p));
                Ok(())
            }
            "sign_file" => {
                let owner = self.panel.as_ref().and_then(|p| p.views.first()).map(|v| v.input().0);
                let title = say!("The file of the client that you have made");
                let Some(file) = choose_file(owner.unwrap_or(self.control.0), &title) else { return Ok(()) };
                let text = std::fs::metadata(&file).ok().filter(|m| m.len() < 1 << 16);
                let text = text.and_then(|_| std::fs::read_to_string(&file).ok());
                self.client_is(
                    &text.ok_or_else(|| say!("This file cannot be read as the file of a client."))?,
                )
            }
            "sign_paste" => {
                let text = clipboard::get(self.control.0).unwrap_or_default();
                self.client_is(&text)
            }
            "sign_open" => {
                if let Some(At { step: Step::Waiting(w), .. }) = &self.sign.at {
                    let page = w.page.whole();
                    self.browse_to(&page);
                }
                Ok(())
            }
            "sign_other" => {
                if let Some(a) = &mut self.sign.at {
                    a.step = Step::Client(None);
                }
                Ok(())
            }
            _ => {
                self.sign.at = None;
                Ok(())
            }
        }
    }

    /// Ask in the browser, or for a client when there is none yet.
    fn begin(&mut self, service: Arc<Service>, again: Option<u32>) -> Result<(), String> {
        self.sign.at = None;
        let step = match self.hub.sources.items.services.client(&service) {
            None => Step::Client(None),
            Some(client) => {
                self.sign.number += 1;
                let n = self.sign.number;
                let tell = move |g| post(Event::Source(Box::new(News::Signed(n, g))));
                let waiting = sign_in(service.clone(), client, tell)?;
                self.browse_to(&waiting.page.whole());
                Step::Waiting(waiting)
            }
        };
        self.sign.at = Some(At { service, again, step });
        Ok(())
    }

    /// The whole file of a client, or first its name and then its secret. With all of it the sign-in begins.
    fn client_is(&mut self, given: &str) -> Result<(), String> {
        let Some(At { service, again, step: Step::Client(name) }) = &mut self.sign.at else { return Ok(()) };
        let client = if given.trim_start().starts_with('{') {
            client_in(service, given)?
        } else {
            let t = copied(given)?;
            match name.take() {
                None if service.sign_in.secret => {
                    *name = Some(Name(t));
                    return Ok(());
                }
                None => Client { id: t, secret: None },
                Some(Name(id)) => Client { id, secret: Some(t) },
            }
        };
        let (service, again) = (service.clone(), *again);
        self.hub.sources.items.services.keep_client(&service, &client)?;
        self.begin(service, again)
    }

    pub fn signed(&mut self, number: u32, what: Result<Grant, String>) {
        if number != self.sign.number {
            return;
        }
        let Some(a) = self.sign.at.take_if(|a| matches!(a.step, Step::Waiting(_))) else { return };
        let done = what.map_err(|e| format!("{}.", e.trim_end_matches('.'))).and_then(|g| {
            let typed = self.panel.as_ref().and_then(|p| p.session.my.get(FIELD)).map(Val::show);
            let items = &mut self.hub.sources.items;
            items.connected.add_account(&typed.unwrap_or_default(), &a.service, g, a.again)?;
            a.again.into_iter().for_each(|n| items.forget(n));
            Ok(())
        });
        if done.is_ok() && a.again.is_none() {
            self.empty_name();
        }
        self.say_on_page(done.err().unwrap_or_default());
        self.follow_connections();
        self.items_changed();
    }

    /// Tell the service that Reshell does not read this account any more.
    pub(super) fn give_back(&mut self, key: Option<(Arc<Service>, String)>) {
        if let Some((service, renew)) = key {
            withdraw(service, renew, |told| {
                if let Err(why) = told {
                    post(Event::Source(Box::new(News::NotGivenBack(why))));
                }
            });
        }
    }

    pub fn not_given_back(&mut self, why: String) {
        self.say_on_page(why);
        self.news_for_panel = true;
    }

    /// A copy that is tried out by a script must not open pages in the browser of the person, so it writes them down.
    pub(super) fn browse_to(&mut self, page: &str) {
        if cfg!(feature = "fake-mouse")
            && let Some(file) = std::env::var_os("RESHELL_BROWSER")
        {
            let _ = std::fs::write(file, page);
            return;
        }
        self.open_own(page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_service::OURS;

    #[test]
    fn the_page_asks_for_one_thing_after_the_other() {
        let service = Arc::new(Service::parse("google", OURS[0].1).unwrap());
        let items = Items::default();
        let shows = |step| {
            let v = values(
                &items,
                &Sign { number: 1, at: Some(At { service: service.clone(), again: None, step }) },
            );
            (v["sign_client"].holds(), v["sign_waits"].holds(), v["sign_paste"].show())
        };
        assert_eq!(shows(Step::Client(None)), (true, false, "Paste its client ID".into()));
        let named = Step::Client(Some(Name("made-up".into())));
        assert!(!format!("{named:?}").contains("made-up"));
        assert_eq!(shows(named), (true, false, "Paste its secret".into()));
        let v = values(&items, &Sign::default());
        assert!(!v["sign_client"].holds() && !v["sign_waits"].holds());
    }

    #[test]
    fn only_a_name_or_a_secret_is_taken_from_the_clipboard() {
        assert_eq!(copied(" 12-ab.apps.example.org\r\n").unwrap(), "12-ab.apps.example.org");
        for bad in ["", "  ", "two words", "é", &"x".repeat(LONGEST + 1)] {
            assert!(copied(bad).unwrap_err().starts_with("What you have copied"));
        }
    }
}
