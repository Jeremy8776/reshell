//! The mouse goes through a panel.
mod common;
use reshell_skin::*;

fn passing(src: &str) -> Passing {
    parse(src).unwrap_or_else(|e| panic!("{e}")).passing()
}

#[test]
fn a_decorative_panel_lets_the_mouse_through() {
    let of = |src: &str| parse(src).unwrap();
    assert!(of("[panel.a]").panels[0].mouse && !of("[panel.a]").lets_through(0, false));
    let s = of("[panel.a]\nmouse = false\nplace = 'bottom'\n");
    assert!(s.lets_through(0, false) && !s.panels[0].drag, "a bar cannot be dragged then");
    for (rest, why) in [
        ("drag = true\nplace = 'free'", "drag"),
        ("place = 'top'\nslide_away = true", "slide_away"),
        ("window = true\ndrag = false", "window"),
    ] {
        let e = parse(&format!("[panel.a]\nmouse = false\n{rest}")).unwrap_err().to_string();
        assert!(e.contains(why) && e.contains("mouse = false") && e.contains("line 1"), "{e}");
    }
    assert!(parse("[panel.a]\nmouse = 'no'").is_err());
}

#[test]
fn what_needs_the_mouse_is_known() {
    let part = "content = ['b']\n[part.b]\ntext = 'x'\n";
    let click = format!("{part}on.click = 'toggle.x'\n");
    let click = click.replace("toggle.x", "toggle a");
    assert_eq!(passing(&format!("[panel.a]\n{part}")), Passing::Fine);
    assert_eq!(passing(&format!("[panel.a]\n{click}")), Passing::Loses);
    assert_eq!(passing(&format!("[panel.a]\nplace = 'bottom'\n{click}")), Passing::Bar);
    // It lets everything through already, so nothing gets lost.
    assert_eq!(passing(&format!("[panel.a]\nmouse = false\n{click}")), Passing::Fine);
    assert_eq!(passing("[panel.a]\nplace = 'top'\nslide_away = true"), Passing::Hides);
    assert_eq!(passing("[panel.a]\nwindow = true"), Passing::Window);
    let slider = "[panel.a]\ncontent = ['b']\n[part.b]\ntype = 'slider'\nvalue = 'my.x'\n[my]\nx = 1\n";
    assert_eq!(passing(slider), Passing::Loses);
}

#[test]
fn the_person_cannot_lock_themselves_out() {
    let s = parse("[panel.a]\nplace='top'\nslide_away=true\n[panel.b]\nwindow=true\n[panel.c]").unwrap();
    assert_eq!([0, 1, 2].map(|p| s.lets_through(p, true)), [false, false, true]);
}

#[test]
fn a_panel_can_get_out_of_the_way_of_the_mouse() {
    let mut d = common::Desk::new(
        "[panel.a]\ncontent = ['b']\nwhen.hover = { opacity = 0.1 }\n[part.b]\ntext = 'x'\n",
    );
    assert_eq!(d.node("a@7").look.opacity, 1.0);
    d.session.hover = Some("a@7/b".into());
    assert_eq!(d.node("a@7").look.opacity, 0.1, "wherever on it the mouse is");
}
