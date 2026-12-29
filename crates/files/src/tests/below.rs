//! Files of one order that lie in several folders, as a search finds them.
use super::*;

/// The same file, named from the folder of the order.
fn below(f: &Folder, way: &[&str], name: &str) -> Named {
    let path = way.iter().chain([&name]).fold(f.0.clone(), |p, n| p.join(n));
    let below = way.iter().map(|n| n.to_string()).collect();
    Named { below, file: name.into(), stamp: Stamp::of(&path).unwrap() }
}

#[test]
fn an_order_reaches_files_in_the_folders_inside() {
    let f = Folder::new("below");
    create_dir_all(f.join(r"a\b")).unwrap();
    for n in ["top.txt", r"a\one.txt", r"a\b\two.txt", r"a\b\three.txt"] {
        write(f.join(n), n).unwrap();
    }
    let person = Person { ask: &|_| true, windows: false };
    let what = below(&f, &["a", "b"], "two.txt");
    let done = carry_out(Order::Rename { at: f.at(&[]), what, to: "zwei.txt".into() }, &person);
    assert_eq!((done.problem, f.names(r"a\b")), (None, vec!["three.txt".into(), "zwei.txt".to_string()]));
    let what = vec![below(&f, &["a"], "one.txt"), f.named("top.txt")];
    assert_eq!(carry_out(Order::Link { at: f.at(&[]), what }, &person).problem, None);
    assert!(f.join(r"a\one.txt - Shortcut.lnk").exists() && f.join("top.txt - Shortcut.lnk").exists());
    // A folder and something in it: what is in it goes along, and is no mistake.
    let what =
        vec![below(&f, &["a", "b"], "three.txt"), below(&f, &["a"], "b"), below(&f, &["a"], "one.txt")];
    let gone = carry_out(Order::Recycle { at: f.at(&[]), what }, &person);
    assert_eq!((gone.problem, f.names("a")), (None, vec!["one.txt - Shortcut.lnk".to_string()]));
    let back = carry_out(Order::Undo(gone.done.unwrap()), &person);
    assert_eq!((back.problem, f.text(r"a\b\three.txt")), (None, r"a\b\three.txt".to_string()));
}

#[test]
fn there_is_no_way_out_of_the_folder_of_the_order() {
    let f = Folder::new("below out");
    create_dir_all(f.join("in")).unwrap();
    let x = f.file("x.txt", "x");
    let person = Person { ask: &|_| true, windows: false };
    for way in [vec!["..".to_string()], vec!["in".into(), "..".into()], vec!["".into()]] {
        let what = vec![Named { below: way.clone(), ..x.clone() }];
        let out = carry_out(Order::Recycle { at: f.at(&["in"]), what }, &person);
        assert!(out.problem.is_some() && f.join("x.txt").exists(), "{way:?}");
    }
}
