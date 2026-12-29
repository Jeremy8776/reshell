//! What lies in the Recycle Bin and goes back to where it was. Only things that the test has put there itself.
use super::*;

impl Folder {
    /// What lies in the bin and comes from here, as a list of the bin names it.
    fn in_bin(&self) -> Vec<Named> {
        let mut all: Vec<Named> = self
            .binned()
            .into_iter()
            .filter(|p| name_of(p).starts_with("$R"))
            .map(|p| Named {
                stamp: Stamp::of(&p).unwrap(),
                file: p.to_str().unwrap().into(),
                ..Default::default()
            })
            .collect();
        all.sort_by(|a, b| a.file.cmp(&b.file));
        all
    }
}

#[test]
fn out_of_the_bin_to_where_it_was() {
    let f = Folder::new("restore");
    f.folder("in");
    let all = [f.file("a.txt", "one"), f.file(r"in\b.txt", "two")];
    fine(Order::Recycle { at: f.at(&[]), what: all[..1].to_vec() });
    let b = Named { file: "b.txt".into(), ..all[1].clone() };
    fine(Order::Recycle { at: f.at(&["in"]), what: vec![b] });
    // Its folder is gone as well, and a newcomer has the other name.
    remove_dir(f.join("in")).unwrap();
    f.file("a.txt", "new");
    let there = f.in_bin();
    assert_eq!(there.len(), 2);
    let done = fine(Order::Restore(there.clone()));
    assert_eq!((f.text("a.txt"), f.text(r"in\b.txt")), ("new".into(), "two".into()));
    assert_eq!(f.names("").len(), 3, "the other one has got another name");
    assert!(f.binned().is_empty(), "nothing is left of them in the bin");
    // They are gone from there, so doing it twice does nothing.
    assert!(go(Order::Restore(there)).done.is_none());
    back(done);
    assert_eq!((f.names(""), f.names("in")), (vec!["a.txt".to_string(), "in".into()], vec![]));
    assert_eq!(f.in_bin().len(), 2);
}

#[test]
fn only_what_is_in_the_bin_goes_back() {
    let f = Folder::new("restore not");
    let a = f.file("a.txt", "one");
    let whole = Named { file: f.join("a.txt").to_str().unwrap().into(), ..a.clone() };
    assert!(matches!(wrong(Order::Restore(vec![whole])), Problem::Other(_)));
    fine(Order::Recycle { at: f.at(&[]), what: vec![a] });
    let other = Named { stamp: Stamp::new(1, 1), ..f.in_bin()[0].clone() };
    assert_eq!(wrong(Order::Restore(vec![other])), Problem::Another("a.txt".into()));
    assert_eq!(f.in_bin().len(), 1);
}
