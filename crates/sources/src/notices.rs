//! The notifications in Windows' notification centre, and dismissing them.
//!
//! Windows tells only programs with a package when there is a new one, so this looks again and again, and only while somebody
//! shows them. A look tells which there are. What one says is read once. Most of the time it only looks whether Windows has written
//! to its store since, which costs next to nothing.
//!
//! Invariants:
//! - Windows is never asked for access, because that could show a question or change a setting of the person.
//! - No notification is dismissed but those that are named in [`Notices::dismiss`] and [`Notices::press`], and those that are older
//!   than the person has said in [`Notices::expire`]. For these only the time is looked at, and nothing of what they say.
//! - What they say is told to whoever asked and to nobody else. It is in no message about an error.
use crate::listing::local;
use crate::pressing::Buttons;
use crate::toast_store::{Stamp, stamp};
use crate::wait::wait;
use crate::{Answer, Tell, Worker};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::ApplicationModel::AppInfo;
use windows::UI::Notifications::Management::{
    UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::core::Result;

/// One look at 19 of them costs about 40 ms of a processor, here and in Windows together. See `docs/DECISIONS.md`.
const EVERY: Duration = Duration::from_secs(3);
/// So long it believes the store that nothing is new. Nobody promises that the store says so.
const BELIEVED: Duration = Duration::from_secs(30);
/// How long one that has just come counts as fresh.
const FRESH: Duration = Duration::from_secs(6);
/// How long Windows may take to dismiss one. It is not told meanwhile, and comes back if it is still there then.
const LEAVING: Duration = Duration::from_secs(5);
/// How often to look for old ones while nobody shows them, and only when the person has chosen a time. Windows tells nobody when one
/// gets old. Each look costs as much as one of `EVERY`, so with 19 of them less than one thousandth of a processor.
const SWEEP: Duration = Duration::from_secs(60);
/// Windows itself keeps fewer.
const MOST: usize = 500;
const LONGEST_TITLE: usize = 200;
const LONGEST_TEXT: usize = 1000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    /// What Windows calls it.
    pub id: u32,
    /// The program that sent it. `None` when Windows does not know one, as for a program without an entry in the Start menu.
    pub program: Option<Program>,
    /// The first line, and all others. Empty when there is none.
    pub title: String,
    pub text: String,
    /// When it came, by the clock on the wall: `2026-12-27T12:30:05`.
    pub time: String,
    /// The same moment as [`clock`] tells it.
    pub came: i64,
    /// What stands on its buttons, when somebody wants to know. Only those that can be pressed from here. See `pressing`.
    pub buttons: Vec<String>,
}

/// The clock that says when a notification came: tenths of a millionth of a second since 1601, as Windows counts.
pub fn clock() -> i64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}

/// A program that sends notifications.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub name: String,
    /// What Windows calls it, as in the list of all programs.
    pub id: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Noticed {
    /// The newest first.
    pub all: Vec<Notice>,
    /// One of them has come within the last seconds, while they were watched.
    pub fresh: bool,
}

pub struct Notices(Worker<Todo, Answer<Noticed>>);

#[derive(PartialEq)]
pub enum Todo {
    Watch(bool),
    /// Tell the buttons of those that came after this as well.
    Buttons(Option<i64>),
    Dismiss(Vec<u32>),
    /// Dismiss those that are older than this from now on, or none.
    Expire(Option<Duration>),
    /// The one with this number that came then, and which of its buttons.
    Press(u32, i64, usize),
    /// How that went. `Some(true)`: it goes away now. `None`: nobody was told.
    Pressed(u32, i64, Option<bool>),
}

impl Notices {
    /// `tell` gets the news, which is different each time.
    pub fn new(tell: impl Fn(Answer<Noticed>) + Send + 'static) -> Notices {
        Notices(Worker::new("notices", work, Box::new(tell)))
    }
    pub fn watch(&mut self, on: bool) {
        if on || self.0.started() {
            self.0.send(Todo::Watch(on));
        }
    }
    /// Tell which buttons those have that came after this moment, as [`clock`] counts, or do not.
    pub fn buttons(&mut self, since: Option<i64>) {
        if since.is_some() || self.0.started() {
            self.0.send(Todo::Buttons(since));
        }
    }
    /// Press a button of this one, as the person would. It goes away, or comes back when that did not work.
    pub fn press(&mut self, id: u32, came: i64, button: usize) {
        self.0.send(Todo::Press(id, came, button));
    }
    /// Take these out of the notification centre, as the person would.
    pub fn dismiss(&mut self, all: Vec<u32>) {
        self.0.send(Todo::Dismiss(all));
    }
    /// From now on take out each that is older than this, also while nobody shows them. `None`: they stay, as Windows has it.
    pub fn expire(&mut self, after: Option<Duration>) {
        if after.is_some() || self.0.started() {
            self.0.send(Todo::Expire(after));
        }
    }
}

/// One in the list of Windows: its number, when it came, and how to read it. A number can be used again.
type Found<T> = (u32, i64, T);

/// What was seen until now.
#[derive(Default)]
struct Memory {
    known: Vec<(i64, Notice)>,
    /// When the newest came that was ever there, also when it is gone. It may come back.
    newest: Option<i64>,
    /// Those that were dismissed, and until when to believe it.
    leaving: Vec<(u32, Instant)>,
    /// Nobody can say whether those of the first look are new.
    begun: bool,
    /// Until when, and when the one came that is.
    fresh: Option<(Instant, i64)>,
}

impl Memory {
    fn look<T>(&mut self, mut found: Vec<Found<T>>, now: Instant, read: impl Fn(&T) -> Notice) -> Noticed {
        self.leaving.retain(|l| l.1 > now);
        found.retain(|f| !self.leaving.iter().any(|l| l.0 == f.0));
        found.sort_by_key(|f| std::cmp::Reverse((f.1, f.0)));
        found.truncate(MOST);
        let newest = self.newest;
        let mut came = false;
        let one = |(id, at, what): Found<T>| {
            if let Some(k) = self.known.iter().find(|k| (k.0, k.1.id) == (at, id)) {
                return k.clone();
            }
            // One that comes back after all is not new.
            came |= newest.is_none_or(|n| at > n);
            (at, Notice { id, time: local(at).unwrap_or_default(), came: at, ..read(&what) })
        };
        let all: Vec<_> = found.into_iter().map(one).collect();
        self.known = all;
        self.newest = self.newest.max(self.known.first().map(|k| k.0));
        if came && self.begun {
            self.fresh = self.known.first().map(|k| (now + FRESH, k.0));
        }
        self.begun = true;
        // Once it is dismissed, the one before it is not new.
        let there = |at: i64| self.known.first().is_some_and(|k| k.0 >= at);
        self.fresh = self.fresh.filter(|(until, at)| *until > now && there(*at));
        Noticed { all: self.known.iter().map(|k| k.1.clone()).collect(), fresh: self.fresh.is_some() }
    }
}

impl Memory {
    /// Windows has nothing new. What is known gets older all the same. `None`: one may come back, and only Windows knows.
    fn again(&mut self, now: Instant) -> Option<Noticed> {
        let known = self.known.iter().map(|k| (k.1.id, k.0, ())).collect();
        // None of them is read, as they all are known.
        self.leaving.is_empty().then(|| self.look(known, now, |_| Notice::default()))
    }
}

/// What the last whole look found in the store, and when that was.
type Looked = (Option<Stamp>, Instant);

/// Whether Windows has to be asked again.
fn whole(last: Option<Looked>, store: Option<Stamp>, now: Instant) -> bool {
    last.is_none_or(|(was, at)| store.is_none() || was != store || now - at >= BELIEVED)
}

/// Whether one that came then has been there for longer than this. One from the future has not: the clock was changed.
fn is_old(came: i64, now: i64, after: Option<Duration>) -> bool {
    after.is_some_and(|a| i128::from(now) - i128::from(came) > (a.as_nanos() / 100) as i128)
}

/// The old ones, and the others.
fn split<T>(all: Vec<Found<T>>, now: i64, after: Option<Duration>) -> (Vec<Found<T>>, Vec<Found<T>>) {
    all.into_iter().partition(|f| is_old(f.1, now, after))
}

/// Dismiss the old ones. The others are left.
fn without_old(all: Vec<Found<UserNotification>>, after: Option<Duration>) -> Vec<Found<UserNotification>> {
    let (old, left) = split(all, clock(), after);
    if !old.is_empty()
        && let Ok(l) = Listener::Current()
    {
        // One that stays is tried again at the next whole look, and nobody is told of it.
        old.iter().for_each(|f| _ = l.RemoveNotification(f.0));
    }
    left
}

/// Lines stay, and nothing else that cannot be seen.
pub fn plain(t: &str, most: usize) -> String {
    let t = t.trim().replace("\r\n", "\n");
    t.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).take(most).collect()
}

fn program(a: &AppInfo) -> Result<Program> {
    let name = a.DisplayInfo()?.DisplayName()?.to_string();
    Ok(Program { name: plain(&name, LONGEST_TITLE), id: a.AppUserModelId()?.to_string() })
}

fn texts(n: &UserNotification) -> Result<Vec<String>> {
    let v = n.Notification()?.Visual()?;
    // Older programs use other forms. Those have texts as well.
    let b = v.GetBinding(&KnownNotificationBindings::ToastGeneric()?).or_else(|_| v.Bindings()?.GetAt(0))?;
    let all = b.GetTextElements()?.into_iter().filter_map(|t| t.Text().ok());
    Ok(all.map(|t| t.to_string()).filter(|t| !t.trim().is_empty()).collect())
}

fn read(n: &UserNotification) -> Notice {
    let all = texts(n).unwrap_or_default();
    let (title, rest) = all.split_first().map_or(("", &[][..]), |(t, r)| (t, r));
    Notice {
        program: n.AppInfo().and_then(|a| program(&a)).ok(),
        title: plain(title, LONGEST_TITLE),
        text: plain(&rest.join("\n"), LONGEST_TEXT),
        ..Default::default()
    }
}

fn trouble(e: windows::core::Error) -> String {
    format!("Windows does not say which notifications there are (error {:#x})", e.code().0)
}

/// Why Windows lets nobody see or dismiss them, when it does not. It is not asked for access.
pub fn notices_refused() -> Option<String> {
    listener().err()
}

fn listener() -> Answer<Listener> {
    let l = Listener::Current().map_err(trouble)?;
    // After this was switched off, Windows would only say that there are none.
    if l.GetAccessStatus().map_err(trouble)? != Access::Allowed {
        let place = "Windows Settings, Privacy & security, Notifications";
        return Err(format!(
            "Windows does not let programs see your notifications. You can change that in {place}"
        ));
    }
    Ok(l)
}

fn found() -> Answer<Vec<Found<UserNotification>>> {
    let l = listener()?;
    let all = wait(l.GetNotificationsAsync(NotificationKinds::Toast)).map_err(trouble)?;
    let one = |n: UserNotification| Some((n.Id().ok()?, n.CreationTime().ok()?.UniversalTime, n));
    Ok(all.into_iter().filter_map(one).collect())
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<Answer<Noticed>>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut memory: Option<Memory> = None;
    let mut last: Option<Answer<Noticed>> = None;
    let mut looked: Option<Looked> = None;
    let mut buttons: Option<Buttons> = None;
    let mut after: Option<Duration> = None;
    let dismiss = |memory: &mut Option<Memory>, all: Vec<u32>| {
        let Ok(l) = Listener::Current() else { return };
        for id in all.into_iter().filter(|id| l.RemoveNotification(*id).is_ok()) {
            memory.iter_mut().for_each(|m| m.leaving.push((id, Instant::now() + LEAVING)));
        }
    };
    loop {
        let first = match memory {
            Some(_) => line.recv_timeout(EVERY),
            None if after.is_some() => line.recv_timeout(SWEEP),
            None => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if first == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        for t in first.into_iter().chain(line.try_iter()) {
            looked = None;
            match t {
                // What they said is forgotten as soon as nobody shows it.
                Todo::Watch(false) => (memory, last) = (None, None),
                Todo::Watch(true) => {
                    memory.get_or_insert_default();
                }
                Todo::Buttons(since) => buttons = since.map(Buttons::new),
                Todo::Dismiss(all) => dismiss(&mut memory, all),
                Todo::Expire(a) => after = a,
                Todo::Press(id, came, button) => {
                    buttons.iter_mut().for_each(|b| b.press((id, came), button, own.clone()))
                }
                Todo::Pressed(id, _, Some(goes)) => {
                    if goes {
                        dismiss(&mut memory, vec![id]);
                    }
                }
                Todo::Pressed(id, came, None) => buttons.iter_mut().for_each(|b| b.failed((id, came))),
            }
        }
        let Some(m) = &mut memory else {
            if after.is_some() {
                _ = found().map(|f| without_old(f, after));
            }
            continue;
        };
        // Before the look: what comes during it is looked at again.
        let (store, now) = (stamp(), Instant::now());
        // One that is known gets too old without any news from Windows.
        let aged = m.known.iter().any(|k| is_old(k.0, clock(), after));
        let known = (!aged && !whole(looked, store, now)).then(|| m.again(now)).flatten();
        let got = known.map_or_else(
            || {
                let got = found().map(|f| m.look(without_old(f, after), Instant::now(), read));
                // Without an answer there is nothing to go by.
                looked = got.is_ok().then_some((store, now));
                got
            },
            Ok,
        );
        let got = got.map(|mut n| {
            buttons.iter_mut().for_each(|b| b.dress(&mut n.all));
            n
        });
        if last.as_ref() != Some(&got) {
            last = Some(got.clone());
            tell(got);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 134_116_992_000_000_000;

    fn look(m: &mut Memory, all: &[(u32, i64)], now: Instant) -> (Vec<u32>, bool) {
        let all = all.iter().map(|(id, at)| (*id, DAY + at, ())).collect();
        let got = m.look(all, now, |_| Notice { title: "x".into(), ..Default::default() });
        assert!(got.all.iter().all(|n| n.title == "x" && n.time.len() == 19));
        (got.all.iter().map(|n| n.id).collect(), got.fresh)
    }

    #[test]
    fn the_newest_comes_first_and_is_fresh_for_a_while() {
        let (mut m, now) = (Memory::default(), Instant::now());
        assert_eq!(look(&mut m, &[(1, 10), (2, 20)], now), (vec![2, 1], false), "they were there before");
        assert_eq!(look(&mut m, &[(3, 30), (1, 10), (2, 20)], now), (vec![3, 2, 1], true));
        assert_eq!(look(&mut m, &[(1, 10), (3, 30)], now + FRESH / 2), (vec![3, 1], true));
        assert_eq!(look(&mut m, &[(1, 10), (3, 30)], now + FRESH), (vec![3, 1], false));
        // The same number can belong to another one later.
        assert_eq!(look(&mut m, &[(1, 40), (3, 30)], now + FRESH), (vec![1, 3], true));
        // The first one ever is as new as any other.
        let mut m = Memory::default();
        assert_eq!(look(&mut m, &[], now), (vec![], false));
        assert_eq!(look(&mut m, &[(1, 10)], now), (vec![1], true));
    }

    #[test]
    fn what_was_dismissed_is_gone_at_once() {
        let (mut m, now) = (Memory::default(), Instant::now());
        look(&mut m, &[(1, 10), (2, 20)], now);
        m.leaving.push((2, now + LEAVING));
        // Windows still has it for a moment.
        assert_eq!(look(&mut m, &[(1, 10), (2, 20)], now), (vec![1], false));
        // One that had just come takes its freshness with it.
        assert_eq!(look(&mut m, &[(1, 10), (3, 30)], now), (vec![3, 1], true));
        m.leaving.push((3, now + LEAVING));
        assert_eq!(look(&mut m, &[(1, 10), (3, 30)], now), (vec![1], false));
        // If it stays there, it was not dismissed after all, and is not new either.
        for id in [1, 2] {
            let mut stays = Memory::default();
            look(&mut stays, &[(1, 10), (2, 20)], now);
            stays.leaving.push((id, now + LEAVING));
            assert_eq!(look(&mut stays, &[(1, 10), (2, 20)], now).0.len(), 1);
            assert_eq!(look(&mut stays, &[(1, 10), (2, 20)], now + LEAVING), (vec![2, 1], false));
        }
    }

    #[test]
    fn windows_is_asked_when_its_store_has_changed_or_after_a_while() {
        let (now, a, b) = (Instant::now(), Some([(1, 1), (2, 2)]), Some([(1, 1), (3, 2)]));
        assert!(whole(None, a, now), "the first time, and after every order");
        assert!(!whole(Some((a, now)), a, now + EVERY));
        assert!(whole(Some((a, now)), b, now + EVERY));
        assert!(whole(Some((a, now)), a, now + BELIEVED));
        assert!(whole(Some((None, now)), None, now + EVERY), "without a store nobody can say");
    }

    #[test]
    fn what_is_known_gets_older_without_asking_windows() {
        let (mut m, now) = (Memory::default(), Instant::now());
        look(&mut m, &[(1, 10)], now);
        look(&mut m, &[(1, 10), (2, 20)], now);
        let told = |n: Option<Noticed>| n.map(|n| (n.all.iter().map(|n| n.id).collect::<Vec<_>>(), n.fresh));
        assert_eq!(told(m.again(now)), Some((vec![2, 1], true)));
        let later = m.again(now + FRESH).unwrap();
        assert!(!later.fresh && later.all.iter().all(|n| n.title == "x"), "what they say is still known");
        m.leaving.push((2, now + LEAVING));
        assert_eq!(told(m.again(now)), None, "it may come back");
    }

    #[test]
    fn one_is_old_after_the_time_that_the_person_has_said() {
        let (hour, second) = (Duration::from_secs(3600), 10_000_000);
        assert!(!is_old(0, DAY, None), "they stay until somebody says otherwise");
        assert!(!is_old(DAY, DAY + 3600 * second, Some(hour)));
        assert!(is_old(DAY, DAY + 3601 * second, Some(hour)));
        assert!(!is_old(DAY + 9999 * second, DAY, Some(hour)), "the clock was set back");
        assert!(!is_old(i64::MAX, i64::MIN, Some(hour)) && is_old(i64::MIN, i64::MAX, Some(hour)));
    }

    #[test]
    fn only_the_old_ones_go_and_all_others_are_left() {
        let (hour, second) = (Duration::from_secs(3600), 10_000_000);
        let now = DAY + 7200 * second;
        // Two hours, a moment more than one, exactly one, and none.
        let all =
            vec![(1, DAY, ()), (2, now - 3600 * second - 1, ()), (3, now - 3600 * second, ()), (4, now, ())];
        let ids = |all: &[Found<()>]| all.iter().map(|f| f.0).collect::<Vec<_>>();
        let (old, left) = split(all.clone(), now, Some(hour));
        assert_eq!((ids(&old), ids(&left)), (vec![1, 2], vec![3, 4]));
        let (old, left) = split(all, now, None);
        assert_eq!((ids(&old), ids(&left)), (vec![], vec![1, 2, 3, 4]), "nobody has chosen a time");
    }

    #[test]
    fn each_is_read_once() {
        let (mut m, reads) = (Memory::default(), std::cell::Cell::new(0));
        let mut look = |ids: &[u32]| {
            let all = ids.iter().map(|i| (*i, DAY, ())).collect();
            m.look(all, Instant::now(), |_| {
                reads.set(reads.get() + 1);
                Notice::default()
            });
            reads.get()
        };
        assert_eq!([look(&[1, 2]), look(&[1, 2]), look(&[2, 3]), look(&[])], [2, 2, 3, 3]);
    }

    #[test]
    fn texts_are_plain_and_not_endless() {
        assert_eq!(plain(" a\tb\r\nc\u{7} ", 100), "a b\nc ");
        assert_eq!(plain(&"é".repeat(300), LONGEST_TITLE).chars().count(), LONGEST_TITLE);
    }
}
