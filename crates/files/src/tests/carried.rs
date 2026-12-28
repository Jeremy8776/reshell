//! Files that are carried with the mouse, with real files and the object that a program would get.
use super::*;

fn dropped(files: &[PathBuf], moves: bool, at: Place) -> Order {
    Order::Bring { at, files: files.to_vec(), moves }
}

#[test]
fn what_is_dropped_comes_and_goes_back() {
    let f = Folder::new("dropped");
    for d in ["from", "to"] {
        f.folder(d);
    }
    f.file("from\\a.txt", "a");
    f.file("from\\b.txt", "new");
    f.file("to\\b.txt", "old");
    let all = [f.join("from\\a.txt"), f.join("from\\b.txt")];
    let done = fine(dropped(&all, true, f.at(&["to"])));
    assert_eq!((f.names("from").len(), f.names("to").len()), (0, 3));
    assert_eq!(f.text("to\\b.txt"), "old", "nothing is written over");
    back(done);
    assert_eq!(
        (f.names("from"), f.names("to")),
        (vec!["a.txt".into(), "b.txt".into()], vec!["b.txt".to_string()])
    );
    let done = fine(dropped(&all[..1], false, f.at(&["to"])));
    assert_eq!((f.names("from").len(), f.text("to\\a.txt")), (2, "a".into()));
    back(done);
    assert_eq!(f.names("to"), ["b.txt"]);
    // Some programs take it away again at once.
    remove_file(&all[0]).unwrap();
    assert_eq!(wrong(dropped(&all, true, f.at(&["to"]))), Problem::Vanished("a.txt".into()));
    assert_eq!((f.names("from").len(), f.names("to").len()), (1, 1), "then none of them goes");
}

#[test]
fn a_program_gets_the_files_that_were_seen() {
    let f = Folder::new("handed");
    let (a, b) = (f.file("a.txt", "a"), f.file("b.txt", "b"));
    unsafe { OleInitialize(None).unwrap() };
    let mut got = carried(&load(&f.at(&[]), &[b.clone(), a.clone()]).unwrap());
    got.sort();
    assert_eq!(got, [f.join("a.txt"), f.join("b.txt")]);
    // One of them is another file by now, so none goes.
    rename_std(&f, "a.txt", "else.txt");
    f.file("a.txt", "new");
    assert_eq!(load(&f.at(&[]), &[b, a.clone()]).unwrap_err(), Problem::Another("a.txt".into()));
    remove_file(f.join("a.txt")).unwrap();
    assert_eq!(load(&f.at(&[]), &[a]).unwrap_err(), Problem::Vanished("a.txt".into()));
    unsafe { OleUninitialize() };
}

#[test]
fn how_files_and_a_folder_stand_to_each_other() {
    let f = Folder::new("fit");
    f.folder("in");
    f.folder("in\\deep");
    f.file("a.txt", "a");
    let way = |files: &[&str], inside: &[&str], ctrl| {
        let files: Vec<_> = files.iter().map(|n| f.join(n)).collect();
        Fit::of(&files, &f.at(inside)).unwrap().way(Keys { ctrl, ..Keys::default() }, true, true)
    };
    assert_eq!(way(&["a.txt"], &["in"], false), Some(Way::Move), "one disk");
    assert_eq!(way(&["a.txt"], &["in"], true), Some(Way::Copy));
    assert_eq!([way(&["a.txt"], &[], false), way(&["a.txt"], &[], true)], [None, Some(Way::Copy)]);
    // Not into itself, whatever the letters look like.
    assert_eq!(way(&["a.txt", "in"], &["in"], false), None);
    assert_eq!(way(&["IN"], &["in", "deep"], true), None);
    assert_eq!(way(&["in\\deep", "a.txt"], &[], false), Some(Way::Move), "one of two is here already");
    assert_eq!(Fit::of(&[f.join("a.txt")], &f.at(&["gone"])), None);
    assert_eq!(Fit::of(&[], &f.at(&[])), None);
    let share = Fit::of(&[PathBuf::from(r"\\localhost\none\a.txt")], &f.at(&[])).unwrap();
    assert_eq!(share.way(Keys::default(), true, true), Some(Way::Copy), "another disk");
}
