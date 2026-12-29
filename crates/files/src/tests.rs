//! Real files, only in folders made for each test. What goes into the Recycle Bin is found there by the way it had, and
//! taken out again at the end.
//!
//! The clipboard stays as it is: the tests use the object that would be put there.
use super::*;
use std::fs::*;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use windows::Win32::Storage::CloudFilters::*;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO};
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE};
use windows::core::{GUID, HSTRING, PCWSTR};

mod below;
mod carried;
mod restored;
mod zipped;

/// Gone when the test is over, also when it failed.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("reshell files {} {name}", std::process::id()));
        create_dir_all(&p).unwrap();
        // In full letters. Windows may call the folder of the person by a short name.
        Folder(PathBuf::from(p.canonicalize().unwrap().to_str().unwrap().trim_start_matches(r"\\?\")))
    }
    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn file(&self, name: &str, text: &str) -> Named {
        write(self.join(name), text).unwrap();
        self.named(name)
    }
    fn folder(&self, name: &str) -> Named {
        create_dir(self.join(name)).unwrap();
        self.named(name)
    }
    fn named(&self, name: &str) -> Named {
        Named { file: name.into(), stamp: Stamp::of(&self.join(name)).unwrap(), ..Default::default() }
    }
    fn at(&self, inside: &[&str]) -> Place {
        Place {
            root: self.0.to_str().unwrap().into(),
            inside: inside.iter().map(|s| s.to_string()).collect(),
        }
    }
    fn names(&self, inside: &str) -> Vec<String> {
        let mut all: Vec<_> = self
            .join(inside)
            .read_dir()
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }
    fn text(&self, name: &str) -> String {
        read_to_string(self.join(name)).unwrap()
    }
    /// What lies in the bin and comes from here: the notes of Windows and the things themselves.
    fn binned(&self) -> Vec<PathBuf> {
        let bin = PathBuf::from(format!(r"{}\$Recycle.Bin", &self.0.to_str().unwrap()[..2]));
        // With what comes after its name, or it would find what belongs to another test whose folder begins with the same name.
        let mine = format!(r"{}\", self.0.to_str().unwrap());
        let mine: Vec<u8> = mine.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut out = vec![];
        for e in bin.read_dir().into_iter().flatten().flatten() {
            for e in e.path().read_dir().into_iter().flatten().flatten() {
                let name = e.file_name().into_string().unwrap_or_default();
                let Some(rest) = name.strip_prefix("$I") else { continue };
                if read(e.path()).is_ok_and(|b| b.windows(mine.len()).any(|w| w == mine)) {
                    out.extend([e.path(), e.path().with_file_name(format!("$R{rest}"))]);
                }
            }
        }
        out
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        for p in self.binned() {
            let _ = if p.is_dir() { remove_dir_all(p) } else { remove_file(p) };
        }
        let _ = remove_dir_all(&self.0);
    }
}

fn quiet(ask: &dyn Fn(Question) -> bool) -> Person<'_> {
    Person { ask, windows: false }
}
/// Nobody is asked, so a question is a mistake.
fn go(order: Order) -> Outcome {
    carry_out(order, &quiet(&|q| panic!("asked: {q:?}")))
}
/// All went well. What was done.
fn fine(order: Order) -> Done {
    let o = go(order);
    assert_eq!(o.problem, None);
    o.done.expect("something was done")
}
fn back(d: Done) {
    assert_eq!(go(Order::Undo(d)), Outcome::default());
}
fn wrong(order: Order) -> Problem {
    let o = go(order);
    assert_eq!(o.done, None);
    o.problem.expect("a problem")
}
/// Paste without the clipboard of the person.
fn bring_with(files: &[PathBuf], effect: DROPEFFECT, at: Place, ask: &dyn Fn(Question) -> bool) -> Outcome {
    unsafe { OleInitialize(None).unwrap() };
    let mut steps = vec![];
    let found = clip::data(files, effect).and_then(|d| clip::read(&d, 0));
    let problem = found.and_then(|f| {
        assert_eq!(f.moves, effect == DROPEFFECT_MOVE);
        bring(&at, f, &quiet(ask), &mut steps)
    });
    unsafe { OleUninitialize() };
    Outcome { done: (!steps.is_empty()).then_some(Done(steps)), problem: problem.err() }
}
fn brought(files: &[PathBuf], effect: DROPEFFECT, at: Place) -> Done {
    let o = bring_with(files, effect, at, &|q| panic!("asked: {q:?}"));
    assert_eq!(o.problem, None);
    o.done.expect("something came")
}
/// A program of Windows that has to work.
fn tool(program: &str, line: String) {
    let made = std::process::Command::new(program).raw_arg(line).output().unwrap();
    assert!(made.status.success(), "{program}");
}

#[test]
fn endings() {
    assert_eq!(ending("a.b.TXT"), Some("txt".into()));
    assert_eq!([ending("a"), ending(".git")], [None, None]);
}

#[test]
fn another_name_and_back() {
    let f = Folder::new("rename");
    let a = f.file("a.txt", "a");
    let name = |what: &Named, to: &str| Order::Rename { at: f.at(&[]), what: what.clone(), to: to.into() };
    // The same name is no change.
    assert_eq!(go(name(&a, "a.txt")), Outcome::default());
    let done = fine(name(&a, " b.txt "));
    assert_eq!((f.names(""), f.text("b.txt")), (vec!["b.txt".to_string()], "a".into()));
    back(done);
    assert_eq!(f.names(""), ["a.txt"]);
    // Only large letters.
    let done = fine(name(&a, "A.txt"));
    assert_eq!(f.names(""), ["A.txt"]);
    back(done);
    assert_eq!(f.names(""), ["a.txt"]);
    // A folder further down, with a point in its name.
    let d = f.folder("one.two");
    fine(name(&d, "three"));
    f.file("three\\in.txt", "");
    let what = Named {
        file: "in.txt".into(),
        stamp: Stamp::of(&f.join("three\\in.txt")).unwrap(),
        ..Default::default()
    };
    fine(Order::Rename { at: f.at(&["three"]), what, to: "out.txt".into() });
    assert_eq!(f.names("three"), ["out.txt"]);
}

#[test]
fn a_name_that_is_taken_or_is_none() {
    let f = Folder::new("taken");
    let (a, _) = (f.file("a.txt", "a"), f.file("b.txt", "b"));
    let name = |to: &str| Order::Rename { at: f.at(&[]), what: a.clone(), to: to.into() };
    assert_eq!(wrong(name("B.txt")), Problem::Taken("B.txt".into()));
    for bad in ["", "..", "x\\b.txt", "..\\b.txt", "a:b", "what?.txt", "end."] {
        assert_eq!(wrong(name(bad)), Problem::BadName, "{bad}");
    }
    assert_eq!((f.names("").len(), f.text("a.txt"), f.text("b.txt")), (2, "a".into(), "b".into()));
}

#[test]
fn another_ending_is_asked() {
    let f = Folder::new("ending");
    let a = f.file("a.txt", "a");
    let name = |to: &str| Order::Rename { at: f.at(&[]), what: a.clone(), to: to.into() };
    let no = carry_out(name("a.exe"), &quiet(&|q| q != Question::Ending));
    assert_eq!((no, f.names("")), (Outcome::default(), vec!["a.txt".to_string()]));
    let yes = carry_out(name("a"), &quiet(&|q| q == Question::Ending));
    assert_eq!((yes.problem, f.names("")), (None, vec!["a".to_string()]));
}

#[test]
fn an_order_is_about_the_file_that_was_seen() {
    let f = Folder::new("seen");
    let a = f.file("a.txt", "old");
    let all = |a: &Named| {
        let at = || f.at(&[]);
        let what = vec![a.clone()];
        [
            Order::Rename { at: at(), what: a.clone(), to: "b.txt".into() },
            Order::Recycle { at: at(), what: what.clone() },
            Order::Cut { at: at(), what },
        ]
    };
    // Its name belongs to another one now.
    rename_std(&f, "a.txt", "else.txt");
    f.file("a.txt", "new");
    for o in all(&a) {
        assert_eq!(wrong(o), Problem::Another("a.txt".into()));
    }
    assert_eq!((f.text("a.txt"), f.text("else.txt")), ("new".into(), "old".into()));
    // Nobody has to be told that it is gone.
    remove_file(f.join("a.txt")).unwrap();
    for o in all(&a) {
        assert_eq!(go(o), Outcome::default());
    }
    // One of two is another one: neither goes.
    let b = f.file("b.txt", "b");
    f.file("a.txt", "new");
    assert_eq!(wrong(Order::Recycle { at: f.at(&[]), what: vec![b, a] }), Problem::Another("a.txt".into()));
    assert!(f.join("b.txt").exists());
}
fn rename_std(f: &Folder, from: &str, to: &str) {
    std::fs::rename(f.join(from), f.join(to)).unwrap();
}

#[test]
fn no_way_out_of_the_folder() {
    let f = Folder::new("out");
    f.folder("allowed");
    f.folder("other");
    let x = f.file("other\\x.txt", "x");
    let x = Named { file: r"..\other\x.txt".into(), ..x };
    let at = |inside: &[&str]| Place { root: f.join("allowed").to_str().unwrap().into(), ..f.at(inside) };
    assert_eq!(wrong(Order::Recycle { at: at(&[]), what: vec![x.clone()] }), Problem::BadName);
    assert_eq!(wrong(Order::Rename { at: at(&[]), what: x, to: "y.txt".into() }), Problem::BadName);
    assert!(matches!(wrong(Order::NewFolder { at: at(&["..", "other"]) }), Problem::Other(_)));
    // Nor through a link inside.
    tool(
        "cmd",
        format!("/c mklink /J \"{}\" \"{}\"", f.join("allowed\\link").display(), f.join("other").display()),
    );
    assert!(matches!(wrong(Order::NewFolder { at: at(&["link"]) }), Problem::Other(_)));
    assert_eq!(f.names("other"), ["x.txt"]);
}

#[test]
fn into_the_bin_and_out_again() {
    let f = Folder::new("bin");
    let a = f.file("a.txt", "a");
    let d = f.folder("d");
    f.file("d\\in.txt", "in");
    let done = fine(Order::Recycle { at: f.at(&[]), what: vec![a, d] });
    assert_eq!((f.names("").len(), f.binned().len()), (0, 4));
    back(done);
    assert_eq!((f.text("a.txt"), f.text("d\\in.txt")), ("a".into(), "in".into()));
    // Also the notes that Windows keeps in the bin are gone. Without that it would show files that are not there.
    assert_eq!(f.binned().len(), 0);
}

#[test]
fn back_beside_a_newcomer() {
    let f = Folder::new("beside");
    let a = f.file("a.txt", "old");
    let done = fine(Order::Recycle { at: f.at(&[]), what: vec![a] });
    f.file("a.txt", "new");
    back(done);
    assert_eq!((f.names("").len(), f.text("a.txt")), (2, "new".into()));
}

#[test]
fn a_new_folder() {
    let f = Folder::new("new");
    let one = fine(Order::NewFolder { at: f.at(&[]) });
    let two = fine(Order::NewFolder { at: f.at(&[]) });
    assert_eq!(one.there().map(|n| n.file).collect::<Vec<_>>(), ["New folder"], "so that it can be chosen");
    assert_eq!((f.names("").len(), f.names("")[0].as_str()), (2, "New folder"));
    back(two);
    assert_eq!(f.names(""), ["New folder"]);
    // What the person has put in goes along into the bin, not for good.
    f.file("New folder\\mine.txt", "mine");
    back(one);
    assert_eq!(f.names("").len(), 0);
    assert!(f.binned().iter().any(|p| p.join("mine.txt").exists()));
}

#[test]
fn a_new_file_of_a_kind_that_windows_offers() {
    let f = Folder::new("new file");
    let new = |ending: &str| Order::NewFile { at: f.at(&[]), ending: ending.into() };
    let one = fine(new("txt"));
    let two = fine(new("txt"));
    let name = one.there().next().unwrap().file;
    assert_eq!((name.as_str(), f.names("").len()), (new_name("txt").as_str(), 2));
    back(two);
    back(one);
    assert_eq!(f.names("").len(), 0);
    // This one has something in it from the start, and is no empty file with that ending.
    if let Some(Start::These(begins)) = start_of("zip") {
        let zip = fine(new("zip")).there().next().unwrap().file;
        assert_eq!(std::fs::read(f.join(&zip)).unwrap(), begins);
    }
    assert!(matches!(wrong(new("no such kind")), Problem::Other(_)));
}

#[test]
fn paste_copies_and_moves() {
    let f = Folder::new("paste");
    f.file("a.txt", "a");
    f.folder("to");
    f.file("to\\a.txt", "there before");
    let a = [f.join("a.txt")];
    let copy = brought(&a, DROPEFFECT_COPY, f.at(&["to"]));
    // Nothing is written over.
    assert_eq!((f.names("to").len(), f.text("to\\a.txt")), (2, "there before".into()));
    back(copy);
    assert_eq!((f.names("to"), f.binned().len()), (vec!["a.txt".to_string()], 2));
    let moved = brought(&a, DROPEFFECT_MOVE, f.at(&["to"]));
    assert_eq!((f.names(""), f.names("to").len()), (vec!["to".to_string()], 2));
    assert_eq!(f.text("to\\a.txt"), "there before");
    back(moved);
    assert_eq!((f.text("a.txt"), f.names("to")), ("a".into(), vec!["a.txt".to_string()]));
    // Moved to where it is.
    assert_eq!(bring_with(&a, DROPEFFECT_MOVE, f.at(&[]), &|_| false), Outcome::default());
    // Copied to where it is.
    brought(&a, DROPEFFECT_COPY, f.at(&[]));
    assert_eq!((f.names("").len(), f.text("a.txt")), (3, "a".into()));
}

#[test]
fn folders_do_not_grow_together() {
    let f = Folder::new("merge");
    for d in ["d", "to", "to\\d"] {
        f.folder(d);
    }
    f.file("d\\x.txt", "new");
    f.file("to\\d\\x.txt", "old");
    back(brought(&[f.join("d")], DROPEFFECT_MOVE, f.at(&["to"])));
    assert_eq!((f.text("d\\x.txt"), f.text("to\\d\\x.txt")), ("new".into(), "old".into()));
    assert_eq!(f.names("to"), ["d"]);
}

#[test]
fn a_file_in_use_stays() {
    let f = Folder::new("used");
    let (a, b) = (f.file("a.txt", "a"), f.file("b.txt", "b"));
    let open = OpenOptions::new().read(true).share_mode(1).open(f.join("a.txt")).unwrap();
    let said = |p: Problem| assert!(matches!(&p, Problem::Other(t) if t.contains("in use")), "{p:?}");
    said(wrong(Order::Rename { at: f.at(&[]), what: a.clone(), to: "c.txt".into() }));
    said(wrong(Order::Recycle { at: f.at(&[]), what: vec![a.clone()] }));
    drop(open);
    // The way back is free again later.
    let done = fine(Order::Rename { at: f.at(&[]), what: b, to: "c.txt".into() });
    let open = OpenOptions::new().read(true).share_mode(1).open(f.join("c.txt")).unwrap();
    let o = go(Order::Undo(done));
    said(o.problem.unwrap());
    drop(open);
    back(o.done.unwrap());
    assert_eq!(f.names(""), ["a.txt", "b.txt"]);
}

#[test]
fn without_the_right_nothing_changes() {
    let f = Folder::new("right");
    f.folder("d");
    let x = f.file("d\\x.txt", "x");
    let x = Named { file: "x.txt".into(), ..x };
    let d = f.join("d");
    let me = std::env::var("USERNAME").unwrap();
    tool("icacls", format!("\"{}\" /deny \"{me}:(DE,DC,WD,AD)\"", d.display()));
    tool("icacls", format!("\"{}\" /deny \"{me}:(DE)\"", d.join("x.txt").display()));
    let all = [
        go(Order::Rename { at: f.at(&["d"]), what: x.clone(), to: "y.txt".into() }),
        go(Order::Recycle { at: f.at(&["d"]), what: vec![x] }),
        go(Order::NewFolder { at: f.at(&["d"]) }),
    ];
    tool("icacls", format!("\"{}\" /remove:d \"{me}\" /T", d.display()));
    for o in all {
        assert!(o.done.is_none() && o.problem.is_some(), "{o:?}");
    }
    assert_eq!(f.names("d"), ["x.txt"]);
}

/// Like a stick that is pulled out: the folder is not there any more.
#[test]
fn the_folder_is_gone() {
    let f = Folder::new("gone");
    f.folder("d");
    let x = Named { file: "x.txt".into(), ..f.file("d\\x.txt", "x") };
    let done = fine(Order::Rename { at: f.at(&["d"]), what: x.clone(), to: "y.txt".into() });
    remove_dir_all(f.join("d")).unwrap();
    for o in [
        Order::Rename { at: f.at(&["d"]), what: x.clone(), to: "z.txt".into() },
        Order::Recycle { at: f.at(&["d"]), what: vec![x] },
        Order::NewFolder { at: f.at(&["d"]) },
        Order::Undo(done),
    ] {
        assert!(matches!(wrong(o), Problem::Other(_)));
    }
    // Only the place that something came from is gone.
    f.folder("from");
    f.file("from\\m.txt", "m");
    let done = brought(&[f.join("from\\m.txt")], DROPEFFECT_MOVE, f.at(&[]));
    remove_dir(f.join("from")).unwrap();
    let o = go(Order::Undo(done));
    assert_eq!(o.problem, Some(Problem::NoWayBack("m.txt".into())));
    assert!(o.done.is_some() && f.join("m.txt").exists());
}

#[test]
fn a_way_that_is_too_long() {
    let f = Folder::new("long");
    let part = "x".repeat(120);
    let deep = PathBuf::from(format!(r"\\?\{}\{part}\{part}", f.0.display()));
    create_dir_all(&deep).unwrap();
    write(deep.join("a.txt"), "a").unwrap();
    let what =
        Named { file: "a.txt".into(), stamp: Stamp::of(&deep.join("a.txt")).unwrap(), ..Default::default() };
    let at = || f.at(&[&part, &part]);
    let orders = [
        Order::Rename { at: at(), what: what.clone(), to: "b.txt".into() },
        Order::Recycle { at: at(), what: vec![what] },
    ];
    for o in orders {
        // Whether Windows can or not: the file is there, or in the bin and can come back.
        let o = go(o);
        match o.done {
            Some(d) => back(d),
            None => assert!(o.problem.is_some()),
        }
        assert_eq!(read_to_string(deep.join("a.txt")).unwrap(), "a");
    }
    let _ = remove_dir_all(PathBuf::from(format!(r"\\?\{}", f.0.display())));
}

/// A folder that Windows takes for one of a service such as OneDrive. Nobody is there to deliver its files.
struct Cloud(HSTRING);

impl Cloud {
    /// `None` where Windows does not have it.
    fn new(p: &Path) -> Option<Cloud> {
        let name = HSTRING::from("Reshell test");
        let r = CF_SYNC_REGISTRATION {
            StructSize: size_of::<CF_SYNC_REGISTRATION>() as u32,
            ProviderName: PCWSTR(name.as_ptr()),
            ProviderVersion: PCWSTR(name.as_ptr()),
            ProviderId: GUID::from_u128(0x5f2b_7f0e_4f0c_4c1e_9b57_2f6d_0a5c_7e12),
            ..Default::default()
        };
        let mut how =
            CF_SYNC_POLICIES { StructSize: size_of::<CF_SYNC_POLICIES>() as u32, ..Default::default() };
        how.Hydration.Primary = CF_HYDRATION_POLICY_FULL;
        how.Population.Primary = CF_POPULATION_POLICY_ALWAYS_FULL;
        let at = HSTRING::from(p);
        unsafe { CfRegisterSyncRoot(&at, &r, &how, CF_REGISTER_FLAG_NONE) }.ok()?;
        Some(Cloud(at))
    }
    fn file(&self, name: &str) {
        let (name, id) = (HSTRING::from(name), [1u8]);
        let mut one = CF_PLACEHOLDER_CREATE_INFO {
            RelativeFileName: PCWSTR(name.as_ptr()),
            FileIdentity: id.as_ptr() as _,
            FileIdentityLength: 1,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
            ..Default::default()
        };
        one.FsMetadata.FileSize = 5_000_000;
        one.FsMetadata.BasicInfo =
            FILE_BASIC_INFO { FileAttributes: FILE_ATTRIBUTE_NORMAL.0, ..Default::default() };
        unsafe { CfCreatePlaceholders(&self.0, &mut [one], CF_CREATE_FLAG_NONE, None) }.unwrap();
    }
}
impl Drop for Cloud {
    fn drop(&mut self) {
        let _ = unsafe { CfUnregisterSyncRoot(&self.0) };
    }
}

#[test]
fn what_is_only_online() {
    let f = Folder::new("cloud");
    f.folder("sync");
    f.folder("to");
    let Some(cloud) = Cloud::new(&f.join("sync")) else {
        println!("left out: this Windows has no files that are only online");
        return;
    };
    cloud.file("film.mp4");
    let film = || f.join("sync\\film.mp4");
    let what = vec![Named { file: "film.mp4".into(), ..f.named("sync\\film.mp4") }];
    // Not into the bin, and not the folder it is in either.
    assert_eq!(wrong(Order::Recycle { at: f.at(&["sync"]), what }), Problem::Online("film.mp4".into()));
    let folder = vec![f.named("sync")];
    assert_eq!(wrong(Order::Recycle { at: f.at(&[]), what: folder }), Problem::Online("sync".into()));
    // It is said before the download. After a no nothing happens.
    let asked = std::cell::Cell::new(0);
    for effect in [DROPEFFECT_COPY, DROPEFFECT_MOVE] {
        let o = bring_with(&[film()], effect, f.at(&["to"]), &|q| {
            assert_eq!(q, Question::Download);
            asked.set(asked.get() + 1);
            false
        });
        assert_eq!(o, Outcome::default());
    }
    assert_eq!((asked.get(), f.names("to").len()), (2, 0));
    // A move inside the same service leaves it online, so nobody is asked.
    create_dir(f.join("sync\\in")).unwrap();
    brought(&[film()], DROPEFFECT_MOVE, f.at(&["sync", "in"]));
    assert_eq!(f.names("sync\\in"), ["film.mp4"]);
    assert!(cloud::online(&f.join("sync\\in\\film.mp4")));
}

#[test]
fn a_shortcut_beside_the_file() {
    let f = Folder::new("link");
    let (a, d) = (f.file("a b.txt", "a"), f.folder("d"));
    f.file("d - Shortcut.lnk", "mine");
    let done = fine(Order::Link { at: f.at(&[]), what: vec![a.clone(), d] });
    let two = fine(Order::Link { at: f.at(&[]), what: vec![a] });
    let all = [
        "a b.txt",
        "a b.txt - Shortcut (2).lnk",
        "a b.txt - Shortcut.lnk",
        "d",
        "d - Shortcut (2).lnk",
        "d - Shortcut.lnk",
    ];
    assert_eq!(f.names(""), all);
    assert_eq!(f.text("d - Shortcut.lnk"), "mine", "nothing is written over");
    // Windows writes the path in the letters of this computer as well, which are one byte each here.
    let (link, name) = (std::fs::read(f.join("a b.txt - Shortcut.lnk")).unwrap(), b"\\a b.txt\0");
    assert!(link.windows(name.len()).any(|w| w == name), "it leads to the file");
    back(two);
    back(done);
    assert_eq!(f.names(""), ["a b.txt", "d", "d - Shortcut.lnk"]);
}
