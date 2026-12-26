//! The stand-in with real processes, on a desktop of its own: neither Explorer nor any program of the person is on
//! it, and `FindWindow` sees only what is. This program plays all parts itself, so it has its own `main`.
use reshell_taskbar::{Explorer, Taskbar};
use reshell_tray::*;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const CLICKED: u32 = WM_APP + 9;
const LIMIT: Duration = Duration::from_millis(1000);
const LONG: Duration = Duration::from_secs(10);
/// An icon that never answers, so all the time is used.
const NOBODY: Key = Key::Guid(1);

/// From here on this thread sees only the windows of this desktop.
fn go_to(desktop: &str) {
    let all = 0x1000_0000;
    let d = unsafe {
        CreateDesktopW(&HSTRING::from(desktop), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), all, None)
    };
    unsafe { SetThreadDesktop(d.unwrap()) }.unwrap();
}

fn taskbar() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.ok()
}

fn window(class: PCWSTR, procedure: WNDPROC) -> HWND {
    unsafe {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: procedure, lpszClassName: class, ..Default::default() });
        CreateWindowExW(WS_EX_TOPMOST, class, None, WS_POPUP, 5, 6, 70, 80, None, None, None, None).unwrap()
    }
}

fn messages() {
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        unsafe { DispatchMessageW(&m) };
    }
}

thread_local! {
    static ICONS: RefCell<BTreeSet<(u32, u32)>> = const { RefCell::new(BTreeSet::new()) };
}

/// What Explorer does with icons and bars, as far as it matters here.
extern "system" fn explorer(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_COPYDATA => {
            let c = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
            let n = |i: usize| unsafe { *(c.lpData as *const u32).add(i) };
            if c.dwData != 1 {
                println!("bar");
                return LRESULT(ABS_AUTOHIDE as isize);
            }
            let icon = (n(3), n(4));
            let done = match n(1) {
                0 => ICONS.with_borrow_mut(|i| i.insert(icon)),
                2 => ICONS.with_borrow_mut(|i| i.remove(&icon)),
                _ => ICONS.with_borrow(|i| i.contains(&icon)),
            };
            println!("icon {} {done}", n(1));
            LRESULT(done as isize)
        }
        WM_COMMAND => {
            println!("order {}", wp.0);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

fn add_icon(h: HWND) -> bool {
    let mut n = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 7,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: CLICKED,
        hIcon: unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap(),
        ..Default::default()
    };
    n.szTip.iter_mut().zip("Two\nlines".encode_utf16()).for_each(|(to, from)| *to = from);
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &n) }.as_bool();
    n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    added && unsafe { Shell_NotifyIconW(NIM_SETVERSION, &n) }.as_bool()
}

/// A program with an icon.
extern "system" fn program(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == CLICKED {
        println!("clicked {} {} at {}", lp.0 & 0xffff, lp.0 >> 16, wp.0);
    } else if m == unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) } {
        println!("again {}", add_icon(h));
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

/// Another process, and what it says.
struct Actor(Child, Receiver<String>);

impl Actor {
    fn start(part: &str, desktop: &str) -> Actor {
        let me = std::env::current_exe().unwrap();
        let mut c = Command::new(me).args([part, desktop]).stdout(Stdio::piped()).spawn().unwrap();
        let out = BufReader::new(c.stdout.take().unwrap());
        let (tx, rx) = channel();
        std::thread::spawn(move || out.lines().map_while(Result::ok).try_for_each(|l| tx.send(l)));
        Actor(c, rx)
    }
    fn says(&self) -> String {
        self.1.recv_timeout(LONG).expect("nothing was said")
    }
    fn said(&self) -> Vec<String> {
        // What was sent is there already, but may still be on its way through the pipe.
        std::iter::from_fn(|| self.1.recv_timeout(Duration::from_millis(200)).ok()).collect()
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Do this while the stand-in is there.
fn meanwhile<T: Send + 'static>(desktop: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let desktop = desktop.to_string();
    let other = std::thread::spawn(move || {
        go_to(&desktop);
        std::thread::sleep(Duration::from_millis(200));
        f()
    });
    listen(&[], vec![NOBODY], LIMIT);
    other.join().unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [part, desktop] = &args[..] {
        go_to(desktop);
        match &part[..] {
            "explorer" => {
                window(w!("Shell_TrayWnd"), Some(explorer));
                println!("ready");
            }
            _ => {
                let h = window(w!("ReshellTest.Program"), Some(program));
                assert!(add_icon(h));
                println!("{}", h.0 as isize);
            }
        }
        return messages();
    }

    let desktop = &format!("ReshellTest{}", std::process::id())[..];
    go_to(desktop);
    assert!(taskbar().is_none(), "this is not a desktop of its own");
    assert!(listen(&[], vec![NOBODY], LIMIT).is_empty() && taskbar().is_none());
    println!("no stand-in without a taskbar: ok");

    let bar = Actor::start("explorer", desktop);
    assert_eq!(bar.says(), "ready");
    let real = taskbar().unwrap();
    let app = Actor::start("program", desktop);
    let owner: isize = app.says().parse().unwrap();
    assert_eq!(bar.said(), ["icon 0 true", "icon 4 true"]);

    let began = Instant::now();
    let told = listen(&[owner], vec![Key::Window(owner, 7)], LIMIT);
    assert!(began.elapsed() < LIMIT, "it stops when it knows enough");
    assert_eq!(taskbar(), Some(real), "and leaves nothing behind");
    let first = &told[0];
    assert_eq!((first.key, first.kind), (Key::Window(owner, 7), Kind::Add));
    assert_eq!((first.message, first.tip.as_deref()), (Some(CLICKED), Some("Two\nlines")));
    assert!(first.icon.is_some());
    assert_eq!(told.iter().find_map(|t| t.version), Some(4));
    println!("a program says how it wants its clicks: ok");

    assert_eq!(app.says(), "again true");
    assert_eq!(bar.said(), ["icon 0 false", "icon 1 true", "icon 4 true"]);
    println!("Explorer hears all of it, and the program is not refused: ok");

    let at = |e: u32| format!("clicked {e} 7 at {}", 20 << 16 | 10);
    assert!(press(Click::Left, owner, CLICKED, 7, 4, (10, 20)));
    assert_eq!(app.said(), [at(WM_LBUTTONDOWN), at(WM_LBUTTONUP), at(NIN_SELECT)]);
    assert!(press(Click::Right, owner, CLICKED, 7, 4, (10, 20)));
    assert_eq!(app.said(), [at(WM_RBUTTONDOWN), at(WM_RBUTTONUP), at(WM_CONTEXTMENU)]);
    println!("clicks arrive: ok");

    let number = real.0 as isize;
    let (seen, found, hides) = meanwhile(desktop, || {
        let order = |h| unsafe { SendMessageW(h, WM_COMMAND, Some(WPARAM(419)), None) };
        order(taskbar().unwrap());
        (taskbar().unwrap().0 as isize, Explorer.window(), Explorer.auto_hide())
    });
    assert!(seen != number, "there was a stand-in");
    assert_eq!((found, hides), (Some(number), true));
    assert_eq!(bar.said(), ["order 419", "bar"]);
    println!("giving the taskbar back works through it: ok");

    let process = bar.0.id();
    let began = Instant::now();
    let other = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        let done = Command::new("taskkill").args(["/f", "/pid", &process.to_string()]).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    });
    listen(&[], vec![NOBODY], LONG);
    assert!(began.elapsed() < Duration::from_secs(3) && taskbar().is_none());
    other.join().unwrap();
    println!("it goes when Explorer goes: ok");
    println!("6 cases passed");
}
