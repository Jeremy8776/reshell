//! Values that are there again after a restart.
use reshell_skin::*;

const SKIN: &str =
    "remember = ['view', 'my.hidden', 'pins']\n[my]\nview = 'tiles'\nhidden = false\npins = []\nother = 1\n";

#[test]
fn what_the_skin_names_is_there_again() {
    let skin = parse(SKIN).unwrap();
    let mut s = Session::default();
    s.adopt(&skin);
    let pin = Record::from([("name".into(), Val::Text("a".into())), ("odd".into(), Val::Picture(1, 1))]);
    s.my.insert("view".into(), Val::Text("large".into()));
    s.my.insert("pins".into(), Val::List(vec![pin]));
    s.my.insert("other".into(), Val::Num(5.0));
    let kept = s.to_remember(&skin);
    assert_eq!(kept.keys().collect::<Vec<_>>(), ["hidden", "pins", "view"]);

    let mut again = Session::default();
    again.adopt(&skin);
    again.recall(&skin, &kept);
    assert_eq!((&again.my["view"], &again.my["other"]), (&Val::Text("large".into()), &Val::Num(1.0)));
    let Val::List(l) = &again.my["pins"] else { panic!() };
    assert_eq!(l[0].len(), 1, "a picture is not kept");
    // Of another form, or no longer named: the skin has changed meanwhile.
    again.recall(&skin, &Record::from([("view".into(), Val::Num(3.0)), ("other".into(), Val::Num(9.0))]));
    assert_eq!((&again.my["view"], &again.my["other"]), (&Val::Text("large".into()), &Val::Num(1.0)));
}

#[test]
fn what_is_too_long_is_not_kept() {
    let skin = parse(SKIN).unwrap();
    let mut s = Session::default();
    s.adopt(&skin);
    s.my.insert("view".into(), Val::Text("x".repeat(2001)));
    s.my.insert("pins".into(), Val::List(vec![Record::new(); 201]));
    assert_eq!(s.to_remember(&skin).keys().collect::<Vec<_>>(), ["hidden"]);
}

#[test]
fn mistakes_are_named() {
    let says = |src: &str| parse(src).unwrap_err().to_string();
    let e = says(&SKIN.replace("'view'", "'vew'"));
    assert!(e.contains("no first value for \"vew\"") && e.contains("Did you mean \"view\""), "{e}");
    let e = says(&format!("{SKIN}[permissions]\nclipboard = true\n[data.c]\nfrom = 'clipboard'\n"));
    assert!(e.contains("cannot remember"), "{e}");
}
