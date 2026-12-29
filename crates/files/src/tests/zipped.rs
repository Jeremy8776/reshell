//! ZIP files: what goes in comes out again, by Windows itself.
use super::*;

/// The mark of a file from the internet, as a browser writes it.
const WEB: &str = "[ZoneTransfer]\r\nZoneId=3\r\n";

fn squeeze(f: &Folder, what: Vec<Named>) -> (Done, String) {
    let done = fine(Order::Compress { at: f.at(&[]), what });
    let name = done.there().next().unwrap().file;
    (done, name)
}

fn seen(f: &Folder, name: &str) -> Named {
    f.named(name)
}

#[test]
fn what_goes_in_comes_out_again() {
    let f = Folder::new("zipped");
    let long = "a line that comes again and again\r\n".repeat(20_000);
    let a = f.file("ünï 文 (1).txt", &long);
    let b = f.folder("sub");
    f.folder("sub\\empty");
    f.file("sub\\@odd.txt", "bee");
    f.file("sub\\none.txt", "");
    f.file("sub\\film.mp4", "not packed twice");
    let (done, name) = squeeze(&f, vec![a, b]);
    assert_eq!(name, "ünï 文 (1).zip");
    let size = metadata(f.join(&name)).unwrap().len();
    assert!(size < long.len() as u64 / 20, "{size}");

    let out = fine(Order::Extract { at: f.at(&[]), what: vec![seen(&f, &name)] });
    let to = out.there().next().unwrap().file;
    assert_eq!(to, "ünï 文 (1)");
    assert!(f.text(&format!("{to}\\ünï 文 (1).txt")) == long);
    let sub = format!("{to}\\sub");
    assert_eq!(f.names(&sub), ["@odd.txt", "empty", "film.mp4", "none.txt"]);
    assert_eq!(f.text(&format!("{sub}\\film.mp4")), "not packed twice");
    let time = |p: PathBuf| metadata(p).unwrap().modified().unwrap();
    let apart = time(f.join("ünï 文 (1).txt")).duration_since(time(f.join(&format!("{to}\\ünï 文 (1).txt"))));
    assert!(apart.map_or_else(|e| e.duration(), |d| d).as_secs() <= 2, "DOS counts in twos");

    // Again: neither one is written over.
    let (two, name) = squeeze(&f, vec![seen(&f, "ünï 文 (1).txt")]);
    assert_eq!(name, "ünï 文 (1) (2).zip");
    for d in [two, out, done] {
        back(d);
    }
    assert_eq!(f.names(""), ["sub", "ünï 文 (1).txt"]);
}

#[test]
fn a_file_from_the_internet_stays_one() {
    let f = Folder::new("zipped web");
    let a = f.file("a.exe", "MZ, not really");
    let (_, name) = squeeze(&f, vec![a]);
    write(f.join(&format!("{name}:Zone.Identifier")), WEB).unwrap();
    fine(Order::Extract { at: f.at(&[]), what: vec![seen(&f, &name)] });
    let mark = read_to_string(f.join("a\\a.exe:Zone.Identifier"));
    assert!(mark.as_ref().is_ok_and(|m| m.contains("ZoneId=3")), "{mark:?}");
}

#[test]
fn nothing_is_left_of_one_that_could_not_be_made() {
    let f = Folder::new("zipped busy");
    let (a, b) = (f.file("a.txt", "a"), f.file("b.txt", "b"));
    // A program has it open and lets nobody read it.
    let busy = OpenOptions::new().read(true).share_mode(0).open(f.join("b.txt")).unwrap();
    let p = wrong(Order::Compress { at: f.at(&[]), what: vec![a, b] });
    drop(busy);
    assert!(matches!(&p, Problem::Other(t) if t.contains("b.txt")), "{p:?}");
    assert_eq!(f.names(""), ["a.txt", "b.txt"]);
}

#[test]
fn what_is_no_zip_file_is_said() {
    let f = Folder::new("zipped bad");
    let (text, bad) = (f.file("a.txt", "a"), f.file("b.zip", "no zip file"));
    assert!(matches!(wrong(Order::Extract { at: f.at(&[]), what: vec![text] }), Problem::Other(_)));
    let _ = go(Order::Extract { at: f.at(&[]), what: vec![bad] });
    assert_eq!(f.names("b"), [""; 0], "an empty folder at most");
}
