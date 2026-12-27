//! Live pictures of the open windows, and the list with the one used last first.
mod common;
use common::*;
use reshell_skin::*;

const OVERVIEW: &str = "[panel.p]\ncontent=['all']\n[part.all]\ntype='list'\nof='apps.recent'\neach='one'\n\
    [part.one]\ntype='column'\ncontent=['shot','name']\non.click='show item'\n\
    [part.shot]\ntype='window'\n[part.name]\ntext='{item.title}'\n";

fn refused(src: &str) -> String {
    parse(src).unwrap_err().to_string()
}

#[test]
fn the_window_used_last_comes_first() {
    let mut d = Desk::new(OVERVIEW);
    d.apps = apps(3);
    for (a, used) in d.apps.iter_mut().zip([5, 9, 7]) {
        a.used = used;
    }
    let order = |d: &Desk| {
        let all = d.node("p@7/all").kids.into_iter().map(|k| k.key);
        all.map(|k| k.rsplit(':').next().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(order(&d), ["2", "3", "1"]);
    // The buttons of a bar stay where they are.
    let mut bar = Desk::new(&OVERVIEW.replace("apps.recent", "apps"));
    bar.apps = d.apps;
    assert_eq!(order(&bar), ["1", "2", "3"]);
}

#[test]
fn each_entry_shows_its_own_window() {
    let mut d = Desk::new(OVERVIEW);
    d.apps = apps(2);
    let n = d.node("p@7/all/one:2/shot");
    assert_eq!((n.art, n.rect.w, n.rect.h), (Art::Window { app: 2 }, 240.0, 150.0));
    // It reads the open windows, and needs no permission.
    assert!(d.skin.needs().apps && d.skin.asks.nothing());
}

#[test]
fn showing_a_window_never_minimises_it() {
    let mut d = Desk::new(OVERVIEW);
    d.apps = apps(2);
    d.active = Some(2);
    d.trigger("p@7/all/one:2", Trigger::Click, std::time::Instant::now());
    assert_eq!(d.session.effects(), [Effect::ShowWindow(2)]);
}

#[test]
fn it_only_works_with_windows() {
    let alone = refused("[panel.p]\ncontent=['a']\n[part.a]\ntype='window'\n");
    assert!(alone.contains("type = \"window\" only works in a list of \"apps\""), "{alone}");
    let programs = refused(&OVERVIEW.replace("apps.recent", "programs").replace("item.title", "item.name"));
    assert!(programs.contains("only works in a list of \"apps\""), "{programs}");
    assert!(programs.contains("\"show item\" only works"), "{programs}");
    // No window comes to the front by itself.
    let timer = refused(&OVERVIEW.replace("on.click='show item'", "on.hover='show item'"));
    assert!(timer.contains("only works in on.click"), "{timer}");
}
