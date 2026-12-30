//! A box that is drawn around files chooses them, and only one part of a window moves it.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;

/// Two in a row of 100, each 98 by 30, and 32 from one row to the next.
const SKIN: &str = "[permissions]\nfolders=['Desktop']\n[colors]\naccent='#ff0000'\n\
    [data.desk]\nfrom='folder'\nfolder='Desktop'\n\
    [panel.b]\nplace='top'\nwidth=200\nheight=100\npadding=0\ncontent='files'\n\
    [part.files]\ntype='list'\nof='data.desk'\neach='file'\nmost=20000\nchoose='click'\n\
    gap=2\nwidth='fill'\nheight='fill'\ndirection='grid'\ncolumns=2\nalign='left'\nscroll=true\n\
    [part.file]\nheight=30\nwidth=99\ntext='{item.name}'\n";
const LIST: &str = "b@7/files";

fn desk(n: u64) -> Desk {
    let mut d = Desk::new(SKIN);
    let one = |id: u64| {
        let r = Record::from([
            ("id".into(), Val::Text(id.to_string())),
            ("name".into(), Val::Text(format!("file {id}"))),
        ]);
        (r, FileMark { id, file: format!("file {id}"), folder: false, stamp: [id, 0], ..Default::default() })
    };
    let (list, files) = (1..=n).map(one).unzip();
    d.session.hear("desk", &Rc::new(Answer { list, files, known: true, ..Default::default() }));
    d
}
fn key(n: u64) -> String {
    format!("{LIST}/file:{n}")
}
/// Where the entries are, as the program works it out, and how far the list has gone.
fn entries(d: &Desk) -> (Vec<(String, Rect)>, f32) {
    let n = d.node(LIST);
    let all = match &n.rows {
        Some(r) => {
            let its = d.session.shown_in(&d.skin, LIST).into_iter().enumerate();
            its.map(|(i, e)| (e.0, r.spot(i))).collect()
        }
        None => n.kids.iter().filter(|k| k.part.is_some()).map(|k| (k.key.clone(), k.touch)).collect(),
    };
    (all, n.scroll.map_or(0.0, |s| s.0))
}
/// A place in the list, as it is on the screen.
fn at(d: &Desk, x: f32, y: f32) -> (f32, f32) {
    let r = d.node(LIST).touch;
    (r.x + x, r.y + y)
}
fn begin(d: &mut Desk, how: Gather, x: f32, y: f32) {
    let (from, gone) = (at(d, x, y), entries(d).1);
    d.session.begin_band(LIST, how, from, gone);
}
fn stretch(d: &mut Desk, x: f32, y: f32) {
    let ((all, gone), to) = (entries(d), at(d, x, y));
    d.session.stretch_band(&all, to, gone);
}
fn chosen(d: &Desk, n: u64) -> Vec<u64> {
    (1..=n).filter(|i| d.session.is_chosen(&key(*i))).collect()
}
fn band(d: &Desk) -> Option<Node> {
    d.scene("b").body.find("b@7/~band").cloned()
}

#[test]
fn what_the_box_touches_is_chosen_and_let_go_again() {
    let mut d = desk(6);
    d.session.choose(&d.skin, &key(6), false, false);
    begin(&mut d, Gather::Only, 198.0, 60.0);
    stretch(&mut d, 150.0, 40.0);
    assert_eq!(chosen(&d, 6), [4], "the one from before is not any more");
    stretch(&mut d, 50.0, 10.0);
    assert_eq!(chosen(&d, 6), [1, 2, 3, 4], "also towards the left and up");
    stretch(&mut d, 150.0, 40.0);
    assert_eq!(chosen(&d, 6), [4]);
    d.session.end_band(true);
    assert_eq!((chosen(&d, 6), band(&d)), (vec![4], None));
}

#[test]
fn shift_adds_ctrl_turns_round_and_a_lost_mouse_changes_nothing() {
    for (how, want) in [(Gather::Add, vec![1, 2, 6]), (Gather::Flip, vec![2, 6]), (Gather::Only, vec![1, 2])]
    {
        let mut d = desk(6);
        d.session.choose(&d.skin, &key(1), true, false);
        d.session.choose(&d.skin, &key(6), true, false);
        begin(&mut d, how, 10.0, 5.0);
        // It passes the row below, and comes back.
        stretch(&mut d, 150.0, 60.0);
        stretch(&mut d, 150.0, 20.0);
        assert_eq!(chosen(&d, 6), want, "{how:?}");
        d.session.end_band(false);
        assert_eq!(chosen(&d, 6), [1, 6], "{how:?}");
    }
}

#[test]
fn what_has_scrolled_away_stays_in_the_box() {
    for n in [40, 4000] {
        let mut d = desk(n);
        begin(&mut d, Gather::Only, 10.0, 5.0);
        stretch(&mut d, 20.0, 90.0);
        assert_eq!(chosen(&d, 40), [1, 3, 5], "{n}");
        d.session.scrolls.insert(LIST.into(), 320.0);
        stretch(&mut d, 20.0, 90.0);
        assert_eq!(chosen(&d, 40), (0..13).map(|i| i * 2 + 1).collect::<Vec<_>>(), "{n}");
        // The keys go on from where the mouse is.
        assert_eq!(d.session.cursor(), Some(&key(25)[..]));
    }
}

#[test]
fn the_box_is_drawn_over_the_list_and_not_beyond_it() {
    let mut d = desk(6);
    let list = d.node(LIST).touch;
    begin(&mut d, Gather::Only, 20.0, 10.0);
    stretch(&mut d, 60.0, 50.0);
    let n = band(&d).unwrap();
    assert_eq!(n.rect, rect(list.x + 20.0, list.y + 10.0, 40.0, 40.0));
    assert_eq!((n.look.border.r, n.look.border.g), (1.0, 0.0), "in the accent of the skin");
    let hit = d.scene("b").hit(list.x + 30.0, list.y + 20.0).unwrap().key.clone();
    assert!(hit.starts_with(LIST), "the mouse goes through it: {hit}");
    stretch(&mut d, 999.0, 999.0);
    let r = band(&d).unwrap().rect;
    assert_eq!((r.right(), r.bottom()), (list.right(), list.bottom()));
}

#[test]
fn a_handle_is_a_part_of_a_panel_that_moves() {
    let of = |more: &str| {
        format!("[panel.a]\n{more}\ncontent=['top','rest']\n[part.top]\ntext='a'\n[part.rest]\ntext='b'\n")
    };
    let s = parse(&of("window=true\nhandle='top'")).unwrap();
    assert_eq!(s.panels[0].handle.as_deref(), Some("top"));
    assert_eq!(parse(&of("window=true")).unwrap().panels[0].handle, None);
    let wrong = |more: &str| parse(&of(more)).unwrap_err().to_string();
    assert!(wrong("window=true\nhandle='head'").contains("there is no \"head\""));
    assert!(wrong("window=true\ndrag=false\nhandle='top'").contains("handle needs drag = true"));
}
