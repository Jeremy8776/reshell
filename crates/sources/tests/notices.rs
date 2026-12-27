//! Notifications of our own, posted without a pop-up and without a sound, seen and dismissed again. No other one is touched,
//! and what others say is never written anywhere.
//! By hand, because they stand in the notification centre of Windows meanwhile, and only one that has a desktop:
//! `cargo test -p reshell-sources --test notices -- --ignored`.
use reshell_sources::*;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager as Manager};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};
use windows::core::{HSTRING, w};

const NAME: &str = "Reshell.Test";
const KEY: &str = r"Software\Classes\AppUserModelId\Reshell.Test";
const MARK: &str = "Made by a test of Reshell";

/// Everything that is ours goes at the end, also when the test fails.
struct Own;

impl Own {
    fn new() -> Own {
        let name: Vec<u16> = "Reshell test\0".encode_utf16().collect();
        let (key, at) = (HSTRING::from(KEY), name.as_ptr() as _);
        let size = name.len() as u32 * 2;
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, w!("DisplayName"), REG_SZ.0, Some(at), size) }
            .ok()
            .unwrap();
        Own
    }
    fn post(&self, inside: &str) {
        let x = XmlDocument::new().unwrap();
        let all = format!("<toast><visual>{inside}</visual><audio silent='true'/></toast>");
        x.LoadXml(&HSTRING::from(all)).unwrap();
        let t = ToastNotification::CreateToastNotification(&x).unwrap();
        t.SetSuppressPopup(true).unwrap();
        Manager::CreateToastNotifierWithId(&HSTRING::from(NAME)).unwrap().Show(&t).unwrap();
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        let _ = Manager::History().and_then(|h| h.ClearWithId(&HSTRING::from(NAME)));
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(KEY)) };
    }
}

#[test]
#[ignore = "puts notifications into the notification centre"]
fn ours_are_seen_and_dismissed() {
    let own = Own::new();
    let (tx, news) = channel();
    let mut n = Notices::new(move |a| {
        let _ = tx.send(a);
    });
    // Ours, how many others, whether one is fresh, and how long it took.
    let next = |what: &str, fits: &dyn Fn(&[Notice]) -> bool| {
        let begin = Instant::now();
        loop {
            let left = Duration::from_secs(12).saturating_sub(begin.elapsed());
            let got = news.recv_timeout(left).unwrap_or_else(|_| panic!("{what}")).expect("access");
            let (ours, others): (Vec<_>, Vec<_>) =
                got.all.into_iter().partition(|n| n.title.starts_with(MARK) || n.text.starts_with(MARK));
            if fits(&ours) {
                println!("{what} after {} ms", begin.elapsed().as_millis());
                return (ours, others.len(), got.fresh);
            }
        }
    };
    n.watch(true);
    let (_, others, fresh) = next("the first look", &|o| o.is_empty());
    assert!(!fresh);
    own.post(&format!(
        "<binding template='ToastGeneric'><text>One</text><text>{MARK}</text><text>More</text></binding>"
    ));
    let (ours, _, fresh) = next("a new one", &|o| o.len() == 1);
    assert!(fresh && ours[0].title == "One" && ours[0].text == format!("{MARK}\nMore"));
    assert_eq!((ours[0].time.len(), &ours[0].program), (19, &None));
    // The form of older programs.
    own.post(&format!(
        "<binding template='ToastText02'><text id='1'>{MARK}</text><text id='2'>Old</text></binding>"
    ));
    let (ours, ..) = next("an old form", &|o| o.len() == 2);
    assert_eq!((&ours[0].title[..], &ours[0].text[..]), (MARK, "Old"));
    n.dismiss(vec![ours[1].id]);
    let (left, ..) = next("one dismissed", &|o| o.len() == 1);
    assert_eq!(left[0].id, ours[0].id);
    n.dismiss(vec![ours[0].id]);
    let (_, now, _) = next("both dismissed", &|o| o.is_empty());
    println!("others: {others} before, {now} after");
    // It stays away when nobody hides it any more.
    let (tx, again) = channel();
    let mut fresh = Notices::new(move |a| {
        let _ = tx.send(a);
    });
    fresh.watch(true);
    let seen = again.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    assert!(seen.all.iter().all(|n| !n.title.starts_with(MARK) && !n.text.starts_with(MARK)));
    n.watch(false);
}
