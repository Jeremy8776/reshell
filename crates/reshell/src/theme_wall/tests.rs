//! Laying and giving back, with a made-up desktop in place of the real one.
use super::windows::One;
use super::*;
use std::cell::{Cell, RefCell};

/// Remembers what it was told, as Windows does.
/// The second: it refuses every picture.
struct Made(RefCell<Now>, Cell<bool>);

impl Made {
    fn new(files: &[&str]) -> Made {
        let one = |(i, f): (usize, &&str)| One { id: format!("S{i}"), file: f.to_string(), there: true };
        let screens = files.iter().enumerate().map(one).collect();
        Made(RefCell::new(Now { screens, how: 5, special: None }), Cell::new(false))
    }
    fn files(&self) -> Vec<String> {
        self.0.borrow().screens.iter().map(|s| s.file.clone()).collect()
    }
    fn how(&self) -> i32 {
        self.0.borrow().how
    }
}

impl Desk for Made {
    fn look(&self) -> Result<Now, String> {
        Ok(self.0.borrow().clone())
    }
    fn lay(&self, screen: Option<&str>, file: &str) -> Result<(), String> {
        if self.1.get() {
            return Err("no".into());
        }
        let mut now = self.0.borrow_mut();
        now.screens
            .iter_mut()
            .filter(|s| screen.is_none_or(|i| i == s.id))
            .for_each(|s| s.file = file.into());
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        self.lay(None, "")
    }
    fn position(&self, how: i32) -> Result<(), String> {
        self.0.borrow_mut().how = how;
        Ok(())
    }
}

pub fn folder(name: &str) -> PathBuf {
    let f = std::env::temp_dir().join(format!("reshell-wall-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&f).unwrap();
    f
}
/// A file that stands for a picture, and only its length counts.
pub fn picture(file: &Path, length: usize) -> String {
    std::fs::write(file, vec![b'x'; length]).unwrap();
    file.display().to_string()
}
/// A real one.
fn themed(folder: &Path, name: &str) -> PathBuf {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let f = folder.join(name);
    std::fs::write(&f, include_bytes!("../../../../docs/art/skin-toss.png")).unwrap();
    f
}

#[test]
fn each_screen_gets_its_own_back() {
    let f = folder("own");
    let (a, b) = (picture(&f.join("a.jpg"), 1), picture(&f.join("b.jpg"), 2));
    let (one, two) = (themed(&f, "one.png"), themed(&f, "two.png"));
    let desk = Made::new(&[&a, &b]);
    assert_eq!(give_back(&desk, &f), Ok(()), "there is nothing to give back");
    assert_eq!(lay(&desk, &f, &one), Ok(Heard::Laid));
    assert_eq!((desk.files(), desk.how()), (vec![one.display().to_string(); 2], FILL));
    // Another theme. The one from before is still that of the person.
    assert_eq!(lay(&desk, &f, &two), Ok(Heard::Laid));
    assert_eq!(desk.files(), vec![two.display().to_string(); 2]);
    assert_eq!(lay(&desk, &f, &two), Ok(Heard::Laid), "it lies there already");
    // As after a crash: only the file knows.
    give_back(&desk, &f).unwrap();
    assert_eq!((desk.files(), desk.how(), Note::read(&f)), (vec![a, b], 5, None));
    std::fs::remove_dir_all(f).unwrap();
}

#[test]
fn a_plain_colour_comes_back() {
    let f = folder("colour");
    let one = themed(&f, "one.png");
    let desk = Made::new(&["", ""]);
    lay(&desk, &f, &one).unwrap();
    give_back(&desk, &f).unwrap();
    assert_eq!(desk.files(), ["", ""]);
    std::fs::remove_dir_all(f).unwrap();
}

#[test]
fn what_the_person_chooses_in_windows_stays() {
    let f = folder("theirs");
    let (a, b) = (picture(&f.join("a.jpg"), 1), picture(&f.join("b.jpg"), 2));
    let (one, two) = (themed(&f, "one.png"), themed(&f, "two.png"));
    let desk = Made::new(&[&a, &a]);
    lay(&desk, &f, &one).unwrap();
    // On one screen only: the other one is still ours.
    desk.lay(Some("S0"), &b).unwrap();
    assert!(!theirs(&desk, &f));
    lay(&desk, &f, &two).unwrap();
    assert_eq!(desk.files(), [b.clone(), two.display().to_string()]);
    desk.position(3).unwrap();
    give_back(&desk, &f).unwrap();
    assert_eq!((desk.files(), desk.how()), (vec![b.clone(), a.clone()], 3));
    // On both.
    lay(&desk, &f, &one).unwrap();
    desk.lay(None, &b).unwrap();
    assert!(theirs(&desk, &f) && !theirs(&desk, &f));
    assert_eq!(Note::read(&f), None);
    lay(&desk, &f, &one).unwrap();
    desk.lay(None, &a).unwrap();
    assert_eq!(lay(&desk, &f, &two), Ok(Heard::Theirs));
    assert_eq!(desk.files(), vec![a; 2]);
    std::fs::remove_dir_all(f).unwrap();
}

#[test]
fn nothing_is_changed_that_could_not_be_given_back() {
    let f = folder("special");
    let (a, one) = (picture(&f.join("a.jpg"), 1), themed(&f, "one.png"));
    let desk = Made::new(&[&a]);
    desk.0.borrow_mut().special = Some("a slide show");
    assert!(matches!(lay(&desk, &f, &one), Ok(Heard::Refused(e)) if e.contains("slide show")));
    assert_eq!((desk.files(), Note::read(&f)), (vec![a], None));
    // One that Windows does not take leaves no note, or the next try would think that somebody has changed it.
    desk.0.borrow_mut().special = None;
    desk.1.set(true);
    assert!(lay(&desk, &f, &one).is_err());
    assert_eq!((desk.how(), Note::read(&f)), (5, None));
    // Without a screen nobody can tell, so it is tried again.
    desk.0.borrow_mut().screens[0].there = false;
    assert!(lay(&desk, &f, &one).is_err());
    std::fs::remove_dir_all(f).unwrap();
}

#[test]
fn a_theme_with_a_broken_picture_gives_the_old_one_back() {
    let f = folder("broken");
    let (a, one) = (picture(&f.join("a.jpg"), 1), themed(&f, "one.png"));
    let desk = Made::new(&[&a]);
    lay(&desk, &f, &one).unwrap();
    let inner = f.join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    for (file, part) in
        [(f.join("a.jpg"), "not a picture"), (f.join("gone.png"), "not in its folder"), (inner, "too large")]
    {
        let got = lay(&desk, &f, &file);
        assert!(matches!(&got, Ok(Heard::Failed(e)) if e.contains(part)), "{got:?}");
        assert_eq!(desk.files(), std::slice::from_ref(&a));
    }
    std::fs::remove_dir_all(f).unwrap();
}

#[test]
fn a_new_screen_and_a_lost_picture_are_no_trouble() {
    let f = folder("new");
    let (a, b, one) = (picture(&f.join("a.jpg"), 1), picture(&f.join("b.jpg"), 2), themed(&f, "one.png"));
    let desk = Made::new(&[&a, &b]);
    lay(&desk, &f, &one).unwrap();
    let file = one.display().to_string();
    desk.0.borrow_mut().screens.push(One { id: "S9".into(), file: file.clone(), there: true });
    std::fs::remove_file(&b).unwrap();
    give_back(&desk, &f).unwrap();
    assert_eq!(desk.files(), [a.clone(), file, a]);
    assert_eq!(Note::read(&f), None);
    std::fs::remove_dir_all(f).unwrap();
}
