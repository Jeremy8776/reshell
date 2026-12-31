//! `crash.txt` beside the settings: what went wrong when Reshell came to a sudden end, for whoever repairs it.
//!
//! People hand such a file to others, so it holds nothing of theirs: no title of a window, no typed text, no name of a
//! skin and no folder. A message is only written down if it is known where all of it comes from; the place in the
//! source says the rest. Nothing is sent anywhere.
use crate::{crashes, home, load, store};
use std::backtrace::Backtrace;
use std::fmt::Write;
use std::panic::PanicHookInfo;
use std::path::Path;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

const FILE: &str = "crash.txt";
/// The newest come first, and only these are kept.
const KEPT: usize = 5;
const LINE: &str = "----------------------------------------\n";
const ABOUT: &str =
    "What went wrong in Reshell, the newest first. There are no names, titles or texts of yours in here.\n";

/// What Rust says of a panic that it cannot stop, before it ends the program.
const LAST_WORDS: [&str; 2] =
    ["panic in a function that cannot unwind", "panic in a destructor during cleanup"];

/// From now on, a sudden end is written down.
pub fn watch() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        panicked(info);
    }));
    unsafe { SetUnhandledExceptionFilter(Some(fallen)) };
}

fn panicked(info: &PanicHookInfo) {
    let mut what = String::from("panic");
    if let Some(l) = info.location() {
        let _ = write!(what, " at {}:{}:{}", place(l.file()), l.line(), l.column());
    }
    let said = match info.payload().downcast_ref::<&'static str>() {
        // Part of the program, so there is nothing of a person in it.
        Some(s) => Some(s.to_string()),
        None => info.payload().downcast_ref::<String>().and_then(|s| harmless(s)),
    };
    if ends(info) {
        crashes::count();
    }
    let _ =
        write!(what, "\n{}", said.as_deref().unwrap_or("(The message is left out. It could be private.)"));
    let names = functions(&Backtrace::force_capture().to_string());
    keep(&format!("{what}\n{}\n{names}", steps()));
}

/// Whether the program is at its end after this panic. In another thread of ours only that thread is, unless Windows had called it.
fn ends(info: &PanicHookInfo) -> bool {
    let last = info.payload().downcast_ref::<&'static str>();
    let last = last.is_some_and(|s| LAST_WORDS.iter().any(|w| s.starts_with(w)));
    last || std::thread::current().name() == Some("main")
}

/// The main loop ended with this error of Windows.
pub fn stopped(code: i32) {
    crashes::count();
    keep(&format!("Windows refused something: 0x{code:08X}"));
}

/// Windows ends us, for example because memory was used that is not ours.
unsafe extern "system" fn fallen(p: *const EXCEPTION_POINTERS) -> i32 {
    if let Some(r) = unsafe { p.as_ref().and_then(|p| p.ExceptionRecord.as_ref()) } {
        crashes::count();
        let at = offset(r.ExceptionAddress as usize);
        keep(&format!("exception 0x{:08X} at {at}\n{}", r.ExceptionCode.0, steps()));
    }
    EXCEPTION_CONTINUE_SEARCH
}

/// Write it down. Whatever happens here, the program is on its way out, so nobody is told.
fn keep(what: &str) {
    let _ = add(&home::folder(), &report(what));
}

fn report(what: &str) -> String {
    let t = load::time();
    let thread = std::thread::current();
    format!(
        "{:02}/{:02}/{} {:02}:{:02}, version {}, thread {}\n{}\n",
        t.day,
        t.month,
        t.year,
        t.hour,
        t.minute,
        env!("CARGO_PKG_VERSION"),
        // Threads without a name are not ours.
        thread.name().unwrap_or("of Windows"),
        what.trim_end()
    )
}

fn add(folder: &Path, new: &str) -> Result<(), String> {
    let old = std::fs::read(folder.join(FILE)).unwrap_or_default();
    let old = String::from_utf8_lossy(&old);
    let before = old.split(LINE).skip(1).take(KEPT - 1);
    let all: String = std::iter::once(new).chain(before).flat_map(|e| [LINE, e]).collect();
    store::write(folder, FILE, &format!("{ABOUT}{all}"), |_| true)
}

/// A message that was put together while running may hold anything. These of Rust itself hold numbers, up to the
/// first quotation mark: after it comes the text that was being worked with.
fn harmless(message: &str) -> Option<String> {
    const KNOWN: [&str; 7] = [
        "index out of bounds",
        "range ",
        "slice index ",
        "byte index ",
        "start byte index ",
        "end byte index ",
        "copy_from_slice",
    ];
    if message.starts_with("called `Result::unwrap()` on an `Err` value") {
        return Some(format!("unwrap of an error{}", number(message)));
    }
    let known = KNOWN.iter().any(|k| message.starts_with(k));
    let end = message.find(['`', '\'', '"', '\n']).unwrap_or(message.len());
    known.then(|| message[..end].trim_end().to_string())
}

/// The number that Windows gave an error, if there is one.
fn number(message: &str) -> String {
    let after = message.split("HRESULT(0x").nth(1).unwrap_or_default();
    let code: String = after.chars().take_while(char::is_ascii_hexdigit).take(8).collect();
    if code.is_empty() { code } else { format!(" 0x{code}") }
}

/// The end of a path in the source: the folder of the crate and what is in it. What comes before can hold the name
/// of the person who built it.
fn place(path: &str) -> String {
    let all: Vec<&str> = path.split(['/', '\\']).collect();
    let from = all.iter().rposition(|p| *p == "src").map_or(all.len() - 1, |i| i.saturating_sub(1));
    all[from..].join("/")
}

/// The functions in a printed backtrace, without folders and without the machinery of the panic itself.
fn functions(trace: &str) -> String {
    let mut out = String::new();
    for l in trace.lines().map(str::trim) {
        let name = l.split_once(": ").filter(|(n, _)| n.parse::<u32>().is_ok()).map(|(_, f)| f);
        if let Some(f) = name {
            let _ = write!(out, "\n  {f}");
        } else if let Some(at) = l.strip_prefix("at ") {
            let _ = write!(out, "  {}", place(at));
        }
    }
    out.trim_start_matches('\n').lines().take(60).collect::<Vec<_>>().join("\n")
}

/// Where the calls came from, for a build whose names are in another file.
fn steps() -> String {
    let mut all = [std::ptr::null_mut(); 40];
    let n = unsafe { RtlCaptureStackBackTrace(0, &mut all, None) };
    all[..n as usize].iter().map(|a| offset(*a as usize)).collect::<Vec<_>>().join(" ")
}

/// Counted from the start of the program, which lies elsewhere in memory each time.
fn offset(at: usize) -> String {
    let base = unsafe { GetModuleHandleW(None) }.map_or(0, |m| m.0 as usize);
    // No build of this program comes near that size, so the rest is in a library of Windows.
    match at.checked_sub(base).filter(|o| *o < 1 << 28) {
        Some(o) => format!("+{o:x}"),
        None => "windows".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_text_stays_out() {
        let title = "Letter to Ada";
        for (message, kept) in [
            (format!("no window called {title}"), None),
            (
                "index out of bounds: the len is 3 but the index is 5".into(),
                Some("index out of bounds: the len is 3 but the index is 5"),
            ),
            (
                format!("byte index 5 is not a char boundary; it is inside 'é' (bytes 4..6) of `{title}`"),
                Some("byte index 5 is not a char boundary; it is inside"),
            ),
            (
                format!("end byte index 99 is out of bounds of `{title}`"),
                Some("end byte index 99 is out of bounds of"),
            ),
            (
                format!(
                    "called `Result::unwrap()` on an `Err` value: Error {{ code: HRESULT(0x80070005), message: \"{title}\" }}"
                ),
                Some("unwrap of an error 0x80070005"),
            ),
            (format!("called `Result::unwrap()` on an `Err` value: \"{title}\""), Some("unwrap of an error")),
        ] {
            assert_eq!(harmless(&message).as_deref(), kept, "{message}");
        }
    }

    #[test]
    fn folders_stay_out() {
        assert_eq!(place(r"crates\reshell\src\draw\art.rs"), "reshell/src/draw/art.rs");
        assert_eq!(
            place(r"C:\Users\Ada\.cargo\registry\src\index-1\toml-0.9\src\de.rs:4:2"),
            "toml-0.9/src/de.rs:4:2"
        );
        assert_eq!(place(r"C:\Users\Ada\x.rs"), "x.rs");
        let trace = "   0: reshell::act::open\n             at C:\\Users\\Ada\\reshell\\src\\act.rs:12:3\n   1: main\n";
        assert_eq!(functions(trace), "  reshell::act::open  reshell/src/act.rs:12:3\n  main");
    }

    #[test]
    fn the_newest_come_first_and_old_ones_go() {
        let folder = std::env::temp_dir().join(format!("reshell-crash-{}", std::process::id()));
        for i in 0..7 {
            add(&folder, &report(&format!("fault {i}"))).unwrap();
        }
        let text = std::fs::read_to_string(folder.join(FILE)).unwrap();
        let all: Vec<_> = text.lines().filter(|l| l.starts_with("fault")).collect();
        assert_eq!(all, ["fault 6", "fault 5", "fault 4", "fault 3", "fault 2"]);
        assert!(text.starts_with(ABOUT) && !folder.join("crash.txt.broken").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Run this test again in a process of its own, because the hooks are for all threads. Gives what was written.
    fn end_in_a_child(test: &str, counts: bool, how: fn()) -> String {
        const HERE: &str = "RESHELL_CRASH_TEST";
        if std::env::var_os(HERE).is_some() {
            watch();
            crashes::begin();
            how();
        }
        let folder = std::env::temp_dir().join(format!("reshell-{test}-{}", std::process::id()));
        let done = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("crash::tests::{test}")])
            .env(HERE, "1")
            .env("RESHELL_HOME", &folder)
            .output()
            .unwrap();
        assert!(!done.status.success());
        let text = std::fs::read_to_string(folder.join(FILE)).unwrap();
        let counted = std::fs::read_to_string(folder.join("crashes.txt")).unwrap_or_default();
        std::fs::remove_dir_all(folder).unwrap();
        let ends = counted.lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(ends == 1, counts, "{counted}");
        let user = std::env::var("USERNAME").unwrap_or("?".into());
        assert!(!text.contains(&user) && !text.contains(":\\") && text.contains(" +"), "{text}");
        text
    }

    #[test]
    fn a_panic_is_written_down_without_its_text() {
        let text = end_in_a_child("a_panic_is_written_down_without_its_text", false, || {
            panic!("the title is {}", std::hint::black_box("Letter to Ada"))
        });
        assert!(text.contains("panic at reshell/src/crash.rs:") && text.contains("left out"), "{text}");
        assert!(!text.contains("Ada"), "{text}");
    }

    #[test]
    fn a_panic_that_nothing_can_stop_counts_as_a_crash() {
        extern "system" fn called_by_windows() {
            panic!("no")
        }
        let text = end_in_a_child("a_panic_that_nothing_can_stop_counts_as_a_crash", true, || unsafe {
            SetErrorMode(SEM_NOGPFAULTERRORBOX);
            called_by_windows()
        });
        assert!(text.contains(LAST_WORDS[0]), "{text}");
    }

    #[test]
    fn a_fault_that_is_no_panic_is_written_down() {
        let text = end_in_a_child("a_fault_that_is_no_panic_is_written_down", true, || unsafe {
            // Windows need not make a report of its own.
            SetErrorMode(SEM_NOGPFAULTERRORBOX);
            RaiseException(0xE000_0001, 0, None)
        });
        assert!(text.contains("exception 0xE0000001 at "), "{text}");
    }
}
