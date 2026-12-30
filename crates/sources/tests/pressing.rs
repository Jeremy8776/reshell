//! Two notifications of our own with buttons: each has its own in Windows' store, and a press starts the program that is named to
//! Windows for them and tells it which. That program is this test itself. No other notification is read or touched.
//! By hand, because they stand in the notification centre of Windows meanwhile:
//! `cargo test -p reshell-sources --test pressing -- --ignored`. Names of programs after that, as Windows calls them, tell
//! whether a press could reach these. None of them is started.
use reshell_sources::*;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager as Manager};
use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_FAIL};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};
use windows::Win32::UI::Notifications::*;
use windows::core::*;

const NAME: &str = "Reshell.Test.Press";
const WHO: GUID = GUID::from_u128(0x5b0a7f0e_6f0c_4c55_9d0a_7a1c0f3b9e21);
const MARK: &str = "Made by a test of Reshell";

fn heard() -> PathBuf {
    std::env::current_exe().unwrap().with_extension("heard")
}

#[implement(INotificationActivationCallback)]
struct Ear;
impl INotificationActivationCallback_Impl for Ear_Impl {
    fn Activate(
        &self,
        program: &PCWSTR,
        what: &PCWSTR,
        data: *const NOTIFICATION_USER_INPUT_DATA,
        count: u32,
    ) -> Result<()> {
        let said = |t: PCWSTR| unsafe { t.to_string() }.unwrap_or_default();
        let mut all = vec![said(*program), said(*what)];
        for i in 0..count as usize {
            let d = unsafe { &*data.add(i) };
            all.push(format!("{}={}", said(d.Key), said(d.Value)));
        }
        std::fs::write(heard(), all.join("\n")).map_err(|_| E_FAIL.into())
    }
}

#[implement(IClassFactory)]
struct Makes;
impl IClassFactory_Impl for Makes_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        to: *mut *mut core::ffi::c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        unsafe { IUnknown::from(Ear).query(iid, to).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

/// Windows has started us to hear about a press.
fn listen() {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let f: IClassFactory = Makes.into();
        CoRegisterClassObject(&WHO, &f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
    }
    std::thread::sleep(Duration::from_secs(8));
}

fn write(key: &str, name: PCWSTR, text: &str) {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let (key, size) = (HSTRING::from(key), text.len() as u32 * 2);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_SZ.0, Some(text.as_ptr() as _), size) }
        .ok()
        .unwrap();
}

/// Everything that is ours goes at the end, also when the test fails.
struct Own;
impl Own {
    fn keys() -> [String; 2] {
        [format!(r"Software\Classes\AppUserModelId\{NAME}"), format!(r"Software\Classes\CLSID\{{{WHO:?}}}")]
    }
    fn new() -> Own {
        let [program, object] = Own::keys();
        write(&program, w!("DisplayName"), "Reshell test");
        write(&program, w!("CustomActivator"), &format!("{{{WHO:?}}}"));
        let us = format!("\"{}\"", std::env::current_exe().unwrap().display());
        write(&format!(r"{object}\LocalServer32"), PCWSTR::null(), &us);
        Own
    }
    fn post(&self, number: u32) {
        let x = XmlDocument::new().unwrap();
        let all = format!(
            "<toast launch='letter={number}'><visual><binding template='ToastGeneric'><text>{MARK} é {number}</text></binding></visual>\
             <actions><input id='words' type='text' defaultInput='so'/>\
             <action content='Yes {number}' arguments='yes={number}&amp;x=é'/><action content='No' arguments='no'/></actions>\
             <audio silent='true'/></toast>"
        );
        x.LoadXml(&HSTRING::from(all)).unwrap();
        let t = ToastNotification::CreateToastNotification(&x).unwrap();
        t.SetSuppressPopup(true).unwrap();
        Manager::CreateToastNotifierWithId(&HSTRING::from(NAME)).unwrap().Show(&t).unwrap();
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        let _ = Manager::History().and_then(|h| h.ClearWithId(&HSTRING::from(NAME)));
        for key in Own::keys() {
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) };
        }
        let _ = std::fs::remove_file(heard());
    }
}

/// What the program hears after a press.
fn told(which: &str) -> String {
    let begin = Instant::now();
    while !heard().exists() && begin.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("{which}: pressed in {} ms", begin.elapsed().as_millis());
    std::thread::sleep(Duration::from_millis(50));
    let told = std::fs::read_to_string(heard()).expect("the program was told");
    std::fs::remove_file(heard()).unwrap();
    told
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-Embedding") {
        return listen();
    }
    if !args.iter().any(|a| a.ends_with("ignored")) {
        return println!("puts notifications into the notification centre: only with --ignored");
    }
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let (own, begin) = (Own::new(), clock());
    let _ = std::fs::remove_file(heard());
    [1, 2].iter().for_each(|n| own.post(*n));
    let (tx, news) = channel();
    let mut n = Notices::new(move |a| drop(tx.send(a)));
    n.buttons(Some(begin));
    n.watch(true);
    // Until as many of ours are there, all with their buttons.
    let wait = |many: usize| loop {
        let got = news.recv_timeout(Duration::from_secs(12)).expect("ours").expect("access");
        let ours: Vec<_> = got.all.into_iter().filter(|n| n.title.starts_with(MARK)).collect();
        if ours.len() == many && ours.iter().all(|o| o.buttons.len() == 2) {
            return ours;
        }
    };
    let store = ToastStore::open().expect("the store");
    let mut ours = wait(2);
    while let Some(o) = ours.first().cloned() {
        let which = o.title.strip_prefix(&format!("{MARK} é ")).unwrap();
        assert_eq!(o.buttons, [format!("Yes {which}"), "No".into()]);
        assert_eq!(store.find(o.id, o.came).expect("the same number and the same time").program, NAME);
        assert!(store.find(o.id, o.came + 1).is_none());
        // Nobody runs yet the first time.
        press_notice(o.id, o.came);
        assert_eq!(told(which), format!("{NAME}\nletter={which}\nwords=so"));
        assert!(store.find(o.id, o.came).is_some(), "a click on the notification itself leaves it there");
        n.press(o.id, o.came, 0);
        assert_eq!(told(which), format!("{NAME}\nyes={which}&x=é\nwords=so"));
        // An answered one goes away by itself.
        ours = wait(ours.len() - 1);
        assert!(store.find(o.id, o.came).is_none(), "gone from the store as well");
    }
    let begin = Instant::now();
    assert_eq!(activator("Reshell.Nobody"), None);
    println!("the whole Start menu in {} ms", begin.elapsed().as_millis());
    for program in std::env::args().skip(1).filter(|a| !a.starts_with('-')) {
        println!(
            "{program}: {}",
            if activator(&program).is_some() { "can be told" } else { "cannot be told" }
        );
    }
    println!("ok");
}
