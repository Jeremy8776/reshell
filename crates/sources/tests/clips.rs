//! Made-up texts, copied, seen in Windows' clipboard history, put back and taken out again. What the person has copied is never
//! written anywhere, and is on the clipboard again at the end, also when the test fails. "Clear" is not tried, because it would
//! empty the history of the person.
//! By hand, because it uses the real clipboard for some seconds, and only where the history is on:
//! `cargo test -p reshell-sources --test clips -- --ignored --nocapture`.
use reshell_sources::*;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItem};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

const MARK: &str = "Made by a test of Reshell";
const TEXT: u32 = 13;
/// These are no memory but handles of pictures. Windows makes them again from the other forms.
const PICTURES: [u32; 7] = [2, 3, 9, 14, 0x82, 0x83, 0x8e];
/// Windows keeps 25. Ours must not push out one of the person.
const ROOM: usize = 20;

type Forms = Vec<(u32, Vec<u8>)>;

/// Our window owns what it has copied, and whoever copies next waits until it has heard of that.
fn rest(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn open(owner: HWND) {
    let fine = (0..50).any(|_| {
        let done = unsafe { OpenClipboard(Some(owner)) }.is_ok();
        if !done {
            rest(20);
        }
        done
    });
    assert!(fine, "another program holds the clipboard");
}

fn read(owner: HWND) -> Forms {
    open(owner);
    let mut out = vec![];
    let mut form = 0;
    unsafe {
        loop {
            form = EnumClipboardFormats(form);
            if form == 0 {
                break;
            }
            let Some(h) = GetClipboardData(form).ok().filter(|_| !PICTURES.contains(&form)) else { continue };
            let p = GlobalLock(HGLOBAL(h.0)) as *const u8;
            if !p.is_null() {
                out.push((form, std::slice::from_raw_parts(p, GlobalSize(HGLOBAL(h.0))).to_vec()));
                let _ = GlobalUnlock(HGLOBAL(h.0));
            }
        }
        let _ = CloseClipboard();
    }
    out
}

fn write(owner: HWND, all: &Forms) {
    open(owner);
    unsafe {
        EmptyClipboard().unwrap();
        for (form, bytes) in all {
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).unwrap();
            (GlobalLock(h) as *mut u8).copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            let _ = GlobalUnlock(h);
            let _ = SetClipboardData(*form, Some(HANDLE(h.0)));
        }
        let _ = CloseClipboard();
    }
}

fn words(t: &str) -> Vec<u8> {
    t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
fn text_of(all: &Forms) -> Option<String> {
    let units = all.iter().find(|f| f.0 == TEXT)?.1.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c));
    Some(String::from_utf16_lossy(&units.take_while(|c| *c != 0).collect::<Vec<_>>()))
}

fn history() -> Vec<ClipboardHistoryItem> {
    Clipboard::GetHistoryItemsAsync().unwrap().join().unwrap().Items().unwrap().into_iter().collect()
}
fn said(i: &ClipboardHistoryItem) -> Option<String> {
    Some(i.Content().ok()?.GetTextAsync().ok()?.join().ok()?.to_string())
}
fn is_ours(i: &ClipboardHistoryItem) -> bool {
    said(i).is_some_and(|t| t.starts_with(MARK))
}

/// Everything is as it was at the end, also when the test fails.
struct Own {
    window: HWND,
    forms: Forms,
    /// The entry that was on the clipboard, when it has one.
    first: Option<ClipboardHistoryItem>,
}

impl Own {
    fn new() -> Own {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .unwrap();
        let forms = read(window);
        let first = history().into_iter().next().filter(|i| said(i).is_some() && said(i) == text_of(&forms));
        println!("{} forms kept, in the history: {}", forms.len(), first.is_some());
        Own { window, forms, first }
    }
    fn copy(&self, text: &str, marks: &[(&str, &[u8])]) {
        let mut all = vec![(TEXT, words(text))];
        for (name, holds) in marks {
            all.push((unsafe { RegisterClipboardFormatW(&HSTRING::from(*name)) }, holds.to_vec()));
        }
        write(self.window, &all);
    }
}
impl Drop for Own {
    fn drop(&mut self) {
        for i in history().iter().filter(|i| is_ours(i)) {
            let _ = Clipboard::DeleteItemFromHistory(i);
        }
        match &self.first {
            Some(i) => _ = Clipboard::SetHistoryItemAsContent(i).and_then(|_| Clipboard::Flush()),
            None => write(self.window, &self.forms),
        }
        rest(500);
        println!("the clipboard is as it was: {}", text_of(&read(self.window)) == text_of(&self.forms));
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// Ours among the news, once they fit.
fn next(news: &Receiver<Answer<Vec<Clip>>>, what: &str, fits: impl Fn(&[Clip]) -> bool) -> Vec<Clip> {
    let begin = Instant::now();
    loop {
        let left = Duration::from_secs(5).saturating_sub(begin.elapsed());
        let got = news.recv_timeout(left).unwrap_or_else(|_| panic!("{what}")).expect("the history is on");
        let ours: Vec<Clip> = got.into_iter().filter(|c| c.text.starts_with(MARK)).collect();
        if fits(&ours) {
            println!("{what}: after {} ms", begin.elapsed().as_millis());
            return ours;
        }
    }
}

#[test]
#[ignore = "uses the real clipboard"]
fn ours_are_seen_put_back_and_taken_out() {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if !Clipboard::IsHistoryEnabled().unwrap() {
        return println!("the clipboard history is off, and stays off");
    }
    let before = history().len();
    assert!(before <= ROOM, "there is no room for ours among {before}");
    let own = Own::new();
    let (tx, news) = channel();
    let shrink = |_: &[u8]| None;
    let mut c = Clips::new(shrink, move |a| {
        if let ClipNews::All(a) = a {
            let _ = tx.send(a);
        }
    });
    c.watch(Some(false));
    next(&news, "the first look", |o| o.is_empty());
    let one = format!("{MARK}, one\r\ntwo lines");
    own.copy(&one, &[]);
    let ours = next(&news, "a new one", |o| o.len() == 1);
    assert_eq!((ours[0].text.as_str(), ours[0].time.len()), (&one.replace('\r', "")[..], 19));
    // With a mark none may come, whatever Windows does with it.
    for (mark, holds) in [
        ("ExcludeClipboardContentFromMonitorProcessing", &[0u8; 4]),
        ("CanIncludeInClipboardHistory", &[0; 4]),
    ] {
        own.copy(&format!("{MARK}, {mark}"), &[(mark, holds)]);
        rest(1500);
        let kept = history().iter().any(|i| said(i).is_some_and(|t| t.ends_with(mark)));
        println!("{mark}: Windows has it: {kept}");
        for got in news.try_iter() {
            assert!(got.unwrap().iter().all(|c| !c.text.ends_with(mark)), "{mark} is told");
        }
    }
    own.copy(&format!("{MARK}, wanted"), &[("CanIncludeInClipboardHistory", &[1, 0, 0, 0])]);
    let ours = next(&news, "one that asks for it", |o| o.len() == 2);
    c.put_back(ours[1].id.clone());
    rest(700);
    assert!(text_of(&read(own.window)).as_deref() == Some(&one[..]), "it is on the clipboard again");
    c.remove(ours.iter().map(|o| o.id.clone()).collect());
    next(&news, "taken out", |o| o.is_empty());
    c.watch(None);
    drop(own);
    println!("entries before: {before}, after: {}", history().len());
}
