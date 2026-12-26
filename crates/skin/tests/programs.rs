//! A list of the installed programs: searching it, the entry that is picked, and permission to start one.
mod common;
use common::{Desk, keys};
use reshell_skin::*;
use std::time::Instant;

const LAUNCHER: &str = include_str!("../../../skins/launcher/skin.toml");

fn programs(names: &[&str]) -> Vec<Program> {
    names
        .iter()
        .enumerate()
        .map(|(i, n)| Program { id: 100 + i as u64, name: n.to_string(), ..Default::default() })
        .collect()
}

fn opened() -> Desk {
    let mut d = Desk::new(LAUNCHER);
    d.programs = programs(&["Zoom", "Calculator", "Paint", "Calendar", "Paint 3D"]);
    flip(&mut d);
    d
}

/// What the button on the bar does, and the shortcut.
fn flip(d: &mut Desk) {
    assert!(d.trigger("bar@7/open", Trigger::Click, Instant::now()));
}

fn typed(d: &mut Desk, text: &str) {
    d.session.my.insert("search".into(), Val::Text(text.into()));
    d.session.picks.clear();
}

/// The names in the list, from top to bottom.
fn shown(d: &Desk) -> Vec<String> {
    let s = d.scene("launcher");
    let list = s.body.find("launcher@7/found").unwrap();
    list.kids.iter().filter(|k| k.app.is_some()).map(|k| k.says.clone().unwrap().1).collect()
}

#[test]
fn typing_leaves_what_fits_with_the_best_first() {
    let mut d = opened();
    assert_eq!(shown(&d), ["Zoom", "Calculator", "Paint", "Calendar", "Paint 3D"]);
    typed(&mut d, "cal");
    let mut both = shown(&d);
    both.sort();
    assert_eq!(both, ["Calculator", "Calendar"]);
    typed(&mut d, "paint");
    assert_eq!(shown(&d), ["Paint", "Paint 3D"]);
    typed(&mut d, "qqq");
    assert!(shown(&d).is_empty());
    let s = d.scene("launcher");
    assert!(keys(&s).iter().any(|k| k.ends_with("/nothing")));
    let glide = s.body.find("launcher@7/found/~glide0").unwrap();
    assert!(glide.resting, "that is no entry to pick");
}

#[test]
fn each_opening_starts_with_nothing_typed() {
    let mut d = opened();
    typed(&mut d, "zoom");
    flip(&mut d);
    flip(&mut d);
    assert_eq!(d.session.my["search"], Val::Text(String::new()));
    assert_eq!(shown(&d).len(), 5);
}

#[test]
fn the_picked_entry_carries_the_highlight() {
    let mut d = opened();
    let place = |d: &Desk| {
        let s = d.scene("launcher");
        let list = s.body.find("launcher@7/found").unwrap();
        list.kids.iter().find(|k| k.key.contains("/~glide")).map(|g| g.rect.y)
    };
    let first = place(&d).expect("the first entry is picked");
    d.session.picks.insert("launcher@7/found".into(), 2);
    assert!(place(&d).unwrap() > first);
    // One that is no longer there: the last one is.
    d.session.picks.insert("launcher@7/found".into(), 99);
    assert!(place(&d).is_some());
}

#[test]
fn only_a_click_on_an_entry_starts_it() {
    let mut d = opened();
    typed(&mut d, "zoom");
    let entry = keys(&d.scene("launcher")).into_iter().find(|k| k.ends_with("/icon")).unwrap();
    let entry = entry.strip_suffix("/icon").unwrap();
    assert!(d.trigger(entry, Trigger::Click, Instant::now()));
    assert!(d.session.effects().contains(&Effect::Launch(100)));
    // A skin cannot start one by itself, or without the word in its permissions.
    let list =
        "[panel.a]\ncontent=['l']\n[part.l]\ntype='list'\nof='programs'\neach='e'\n[part.e]\ntext='x'\n";
    let allowed = "[permissions]\nlaunch=true\n";
    parse(&format!("{allowed}{list}on.click='start item'\n")).unwrap();
    assert!(parse(&format!("{list}on.click='start item'\n")).unwrap_err().to_string().contains("launch"));
    for by in ["new", "hover", "scroll_up"] {
        assert!(parse(&format!("{allowed}{list}on.{by}='start item'\n")).is_err(), "{by}");
    }
    assert!(parse(&format!("{allowed}[panel.a]\non.open='start item'\n")).is_err());
}

#[test]
fn only_an_open_launcher_needs_the_programs() {
    let d = Desk::new(LAUNCHER);
    let (bar, launcher) = (d.skin.panel("bar").unwrap(), d.skin.panel("launcher").unwrap());
    assert!(!d.skin.needs_of([bar].into_iter()).programs);
    assert!(d.skin.needs_of([launcher].into_iter()).programs);
    assert!(d.skin.asks.launch && d.skin.panels[launcher].shortcut);
}

#[test]
fn mistakes_are_explained() {
    let list = "[panel.a]\ncontent=['l']\n[part.e]\ntext='x'\n[part.l]\ntype='list'\neach='e'\n";
    for (more, part) in [
        ("of='program'\n", "programs"),
        ("of='programs'\nfind='my.nothing'\n", "my.nothing"),
        ("of='programs'\nmost=0\n", "most"),
        ("of='programs'\nnone='gone'\n", "gone"),
    ] {
        let e = parse(&format!("{list}{more}")).expect_err(more).to_string();
        assert!(e.contains(part), "{more}\n{e}");
    }
    let e = parse("[panel.a]\non.open='empty my.serch'\n[my]\nsearch=''\n").unwrap_err().to_string();
    assert!(e.contains("search"), "{e}");
}
