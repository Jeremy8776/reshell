//! Gets keys to an account, renews them and gives them back.
use crate::fetch::{Trouble, send};
use crate::json::{Path, at, number_at, text_at, whole};
use reshell_address::Url;
use reshell_service::{Client, Grant, Means, Refusal, Service, withdrawal};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// When a service does not say how long a key lasts.
const USUAL: f64 = 3600.0;
/// So much earlier it counts as old, so that it does not end on its way.
const EARLIER: u64 = 60;

/// What an account has now. It is kept only in memory.
#[derive(Clone, Default)]
pub struct Keys {
    pub access: Option<(String, Instant)>,
    /// A newer one than the account came with.
    pub renew: Option<String>,
}

/// Why there is no key or no answer.
pub struct NoKey {
    pub trouble: Trouble,
    /// A new sign-in can help.
    pub sign_again: bool,
    /// What the service means by it, when that is known.
    pub means: Option<Means>,
    /// The page of the service where it can be put right.
    pub link: Option<Box<Url>>,
}

impl From<Trouble> for NoKey {
    fn from(trouble: Trouble) -> NoKey {
        NoKey { trouble, sign_again: false, means: None, link: None }
    }
}

fn name(n: &str) -> Path {
    vec![n.into()]
}

/// Send one of the forms of the crate `service`, and take the key out of the answer.
pub fn ask(s: &Service, form: &str) -> Result<Grant, NoKey> {
    let (status, answer) = send(&s.sign_in.token, form)?;
    let odd = || NoKey::from(Trouble::from(format!("{} gives an answer that is no key", s.name)));
    let all = whole(&answer).map_err(|_| odd())?;
    if !(200..300).contains(&status) {
        let r = Refusal::of(s, &text_at(&all, &name("error")).unwrap_or_default());
        let trouble = Trouble { why: r.why, wait: None, status: Some(status) };
        return Err(NoKey { sign_again: r.ended, ..trouble.into() });
    }
    // It goes into a header, so nothing in it may begin a new line.
    let access = text_at(&all, &name("access_token"));
    let access = access.filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic()));
    let kind = text_at(&all, &name("token_type"));
    if kind.is_some_and(|k| !k.eq_ignore_ascii_case("bearer")) {
        return Err(odd());
    }
    let scopes = text_at(&all, &name("scope")).map(|t| t.split_whitespace().map(String::from).collect());
    Ok(Grant {
        access: access.ok_or_else(odd)?,
        seconds: number_at(&all, &name("expires_in")).unwrap_or(USUAL).clamp(0.0, 86_400.0) as u64,
        renew: text_at(&all, &name("refresh_token")).filter(|t| !t.is_empty()),
        scopes,
    })
}

impl Keys {
    pub fn learn(&mut self, g: Grant) {
        let lasts = Duration::from_secs(g.seconds.saturating_sub(EARLIER));
        self.access = Some((g.access, Instant::now() + lasts));
        self.renew = g.renew.or(self.renew.take());
    }
}

/// The client in the file that a service gives out for it, or in the text of such a file. The message has nothing of it.
pub fn client_in(s: &Service, text: &str) -> Result<Client, String> {
    let wrong = |why: &str| Err(format!("This is not the file of a client: {why}"));
    let Ok(all) = whole(text.as_bytes()) else { return wrong("it is not JSON") };
    let within = s.sign_in.client_file.iter().map(|p| p.split('.').map(String::from).collect::<Path>());
    let Some(found) = within.map(|p| at(&all, &p)).next().unwrap_or(Some(all.clone())) else {
        return wrong("it has to be one for a desktop app");
    };
    let get = |n: &str| text_at(&found, &name(n)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let Some(id) = get("client_id") else { return wrong("there is no client_id in it") };
    Ok(Client { id, secret: get("client_secret") })
}

/// Tell the service that a key does not count any more, on a thread of its own.
pub fn withdraw(s: Arc<Service>, renew: String, tell: impl FnOnce(Result<(), String>) + Send + 'static) {
    let own =
        format!("The connection is removed here. Take the access of Reshell back at {} as well", s.name);
    let ask = move || {
        let told = s.sign_in.withdraw.as_ref().map(|to| send(to, &withdrawal(&renew)));
        tell(match told {
            // 400: it did not count any more.
            Some(Ok((200..=299 | 400, _))) => Ok(()),
            None => Err(format!("{own}, in the settings of your account.")),
            Some(_) => Err(format!("{own}, because {} could not be told.", s.name)),
        });
    };
    let _ = std::thread::Builder::new().name("give back".into()).spawn(ask);
}
