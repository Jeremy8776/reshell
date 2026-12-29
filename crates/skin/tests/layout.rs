//! Where things go, without a window.
mod common;
use common::*;
use reshell_skin::*;

fn bar(more: &str) -> String {
    format!("[panel.b]\nplace='bottom'\nheight=40\nmargin=10\npadding=5\ngap=4\n{more}\n")
}
const TWO: &str = "[part.a]\ntext='ab'\n[part.z]\ntext='abcd'\n";
const BOTH: &str = "content=['a','z']";
const APPS: &str = "[part.apps]\ntype='list'\nof='apps'\neach='app'\nmore='more'\ngap=2\n\
    [part.app]\ntype='row'\npadding=5\ncontent=['icon','title']\non.click='switch item'\nlabel='{item.title}'\n\
    [part.icon]\ntype='icon'\nof='item'\nsize=20\n[part.title]\ntext='{item.title}'\nshrink=true\n\
    [part.more]\ntext='+{more}'\n";

#[test]
fn every_edge() {
    let at = |edge: &str, size: &str| {
        Desk::new(&format!("[panel.b]\nplace='{edge}'\nmargin=10\n{size}\n")).scene("b").body.rect
    };
    assert_eq!(at("top", "width=200\nheight=40"), rect(400.0, 10.0, 200.0, 40.0));
    assert_eq!(at("bottom", "width=200\nheight=40"), rect(400.0, 550.0, 200.0, 40.0));
    assert_eq!(at("left", "width=40\nheight=200"), rect(10.0, 200.0, 40.0, 200.0));
    assert_eq!(at("right", "width=40\nheight=200"), rect(950.0, 200.0, 40.0, 200.0));
    assert_eq!(at("bottom", "width='fill'\nheight=40"), rect(10.0, 550.0, 980.0, 40.0));
    assert_eq!(at("bottom", "width=3000\nheight=40").w, 980.0);
}

#[test]
fn a_panel_fits_its_content_in_the_order_of_the_line() {
    let d = Desk::new(&(bar(BOTH) + TWO));
    // Texts are 21 and 41 wide, plus the gap and twice the padding.
    assert_eq!(d.scene("b").body.rect, rect(462.0, 550.0, 76.0, 40.0));
    assert_eq!(d.node("b@7/a").rect, rect(467.0, 560.0, 21.0, 20.0));
    assert_eq!(d.node("b@7/z").rect, rect(492.0, 560.0, 41.0, 20.0));
    let turned = Desk::new(&(bar("content=['z','a']") + TWO));
    assert_eq!(turned.node("b@7/z").rect.x, 467.0, "keeps its name when it moves");
}

#[test]
fn a_line_that_fills_ends_where_the_others_begin() {
    let of = |how: &str| {
        let d = Desk::new(&format!(
            "[panel.p]\nplace='center'\nwidth=200\npadding=0\ncontent=['row']\n\
            [part.row]\ntype='row'\nwidth='fill'\ngap=0\ncontent=['long','end']\n[part.long]\ntext='A line that is much longer than all the room in this panel'\n{how}\n\
            [part.end]\ntype='shape'\nwidth=50\nheight=20\n"
        ));
        (d.node("p@7/row/long").rect.w, d.node("p@7/row/end").rect.right())
    };
    assert_eq!(of("width='fill'\nwrap=false"), (150.0, 200.0));
    assert!(of("wrap=false").1 > 200.0, "one that is as wide as it is keeps its width");
}

#[test]
fn a_part_can_be_used_twice() {
    let d = Desk::new(&(bar("content=['a','z','a']") + TWO));
    assert!(d.node("b@7/a").rect.x < d.node("b@7/a#2").rect.x);
}

#[test]
fn holders_place_their_children_in_themselves() {
    let src = "[panel.p]\nplace='center'\npadding=10\ncontent=['c']\n\
        [part.c]\ntype='column'\ngap=6\npadding=[3,7]\ncontent=['a','z','g']\n[part.g]\ntype='grid'\ncolumns=2\n\
        gap=2\ncontent=['a','a','z']\n[part.s]\ntype='stack'\ncontent=['a','z']\n"
        .to_string()
        + TWO;
    let d = Desk::new(&src);
    assert_eq!(d.node("p@7/c/a").rect.y, 3.0);
    assert_eq!(d.node("p@7/c/z").rect.y, 29.0);
    // Two columns as wide as the widest.
    let g = d.node("p@7/c/g");
    assert_eq!((g.rect.w, g.rect.h), (84.0, 42.0));
    assert_eq!(g.find("p@7/c/g/z").unwrap().rect.y, 22.0);
    let c = d.node("p@7/c");
    assert_eq!((c.rect.w, c.rect.h), (98.0, 20.0 + 20.0 + 42.0 + 12.0 + 6.0));
    // What can be touched is on the screen.
    assert_eq!(d.node("p@7/c/a").touch.y, c.touch.y + 3.0);
}

#[test]
fn flexible_spaces_share_what_is_left() {
    let src = bar("width='fill'\ncontent=['s','a','s']").replace("gap=4", "gap=0")
        + "[part.s]\ntype='space'\n"
        + TWO;
    assert_eq!(Desk::new(&src).node("b@7/a").rect.cx(), 500.0);
}

#[test]
fn text_breaks_below_other_things_and_not_beside_them() {
    let src = "[panel.p]\nplace='left'\nwidth=80\npadding=5\ncontent=['t']\n[part.t]\ntext='Sat 26 Dec'\n";
    let d = Desk::new(src);
    let n = d.node("p@7/t");
    let Art::Text(t) = &n.art else { panic!() };
    // 70 wide: "Sat 26" fits, "Sat 26 Dec" does not.
    assert_eq!(t.lines.iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["Sat 26", "Dec"]);
    assert_eq!(n.rect.h, 40.0);
    let d = Desk::new(&src.replace("place='left'", "place='top'"));
    let Art::Text(t) = &d.node("p@7/t").art else { panic!() };
    assert_eq!(t.lines.len(), 1);
}

#[test]
fn text_beside_something_breaks_at_what_is_left() {
    // The row has 100: the dot takes 20 and the gap 10, so 70 are left for text.
    let src = "[panel.p]\nplace='left'\nwidth=100\npadding=0\ncontent=['r']\n\
        [part.r]\ntype='row'\nwidth='fill'\ngap=10\ncontent=['dot','t']\n[part.dot]\ntype='shape'\nsize=20\n\
        [part.t]\ntext='ab cd ef gh'\nwrap=true\nwidth='fill'\n";
    let words = |d: &Desk, key: &str| {
        let Art::Text(t) = &d.node(key).art else { panic!() };
        t.lines.iter().map(|l| l.0.clone()).collect::<Vec<_>>()
    };
    let d = Desk::new(src);
    assert_eq!(words(&d, "p@7/r/t"), ["ab cd", "ef gh"]);
    assert_eq!(d.node("p@7/r/t").rect, rect(30.0, 0.0, 70.0, 40.0));
    assert_eq!(d.node("p@7/r").rect.h, 40.0, "the row is as high as its text");
    // The same when the text is in a column of its own.
    let nested =
        src.replace("'dot','t'", "'dot','c'") + "[part.c]\ntype='column'\nwidth='fill'\ncontent=['t']\n";
    assert_eq!(words(&Desk::new(&nested), "p@7/r/c/t"), ["ab cd", "ef gh"]);
    // A short text keeps its line, the long one takes the rest.
    let two = src.replace("'dot','t'", "'s','t'") + "[part.s]\ntext='a b'\nwrap=true\n";
    let d = Desk::new(&two);
    assert_eq!((words(&d, "p@7/r/s"), words(&d, "p@7/r/t").len()), (vec!["a b".to_string()], 2));
}

#[test]
fn buttons_can_be_hit_and_know_what_they_do() {
    let mut d = Desk::new(&(bar("content=['apps']") + APPS));
    d.apps = apps(3);
    d.active = Some(2);
    let s = d.scene("b");
    let n = d.node("b@7/apps/app:2");
    let hit = s.hit(n.touch.cx(), n.touch.cy()).unwrap();
    assert!(hit.key.starts_with(&n.key), "{}", hit.key);
    assert_eq!(n.says, Some((Role::Button, "Window 2".into())));
    d.trigger(&hit.key, Trigger::Click, std::time::Instant::now());
    assert_eq!(d.session.effects(), [Effect::SwitchWindow(2)]);
    assert!(s.hit(n.touch.cx(), s.body.rect.y - 1.0).is_none(), "outside the panel");
    assert_eq!(s.hit(s.body.rect.x + 1.0, n.touch.cy()).unwrap().key, "b@7", "the panel itself");
}

#[test]
fn too_many_windows_never_leave_the_bar() {
    for (n, side, first) in [(3u64, false, true), (12, false, true), (30, false, false), (80, true, true)] {
        let content = if first { "content=['apps','a','z']" } else { "content=['a','apps','z']" };
        let mut src = bar(content) + APPS + TWO;
        if side {
            src = src.replace("place='bottom'\nheight=40", "place='left'\nwidth=140");
        }
        let mut d = Desk::new(&src);
        d.apps = apps(n);
        d.active = Some(n);
        let s = d.scene("b");
        for k in &s.body.kids {
            let (r, p) = (k.rect, s.body.rect);
            assert!(
                r.right() <= p.right() + 0.01 && r.bottom() <= p.bottom() + 0.01,
                "{n} {side}: {} {r:?} {p:?}",
                k.key
            );
        }
        assert!(s.body.find(&format!("b@7/apps/app:{n}")).is_some(), "the window in use has a button");
        let list = s.body.find("b@7/apps").unwrap();
        let shown = list.kids.iter().filter(|k| k.app.is_some()).count();
        let more = s.body.find("b@7/apps/more").map_or(0, |m| match &m.art {
            Art::Text(t) => t.lines[0].0[1..].parse().unwrap(),
            _ => 0,
        });
        assert_eq!(shown + more, n as usize, "{side}");
        let last = list.kids.last().unwrap().rect;
        assert!(last.right() <= list.rect.w + 0.01 && last.bottom() <= list.rect.h + 0.01);
        if n == 12 {
            assert!(
                more == 0 && s.body.find("b@7/apps/app:1/title").is_some_and(|t| t.rect.w < 81.0),
                "titles shrink"
            );
        }
    }
}

#[test]
fn rows_with_a_width_get_narrower_together() {
    let src = "[panel.p]\nplace='center'\nwidth=600\npadding=0\ncontent=['line']\n\
        [part.line]\ntype='row'\nwidth='fill'\ngap=0\ncontent=['tabs','new','room','end']\n\
        [part.tabs]\ntype='list'\nof='apps'\neach='tab'\ndirection='row'\ngap=2\n\
        [part.tab]\ntype='row'\nwidth=170\nshrink=true\ncontent=['name']\n\
        [part.name]\ntext='{item.title}'\nwidth='fill'\nwrap=false\n\
        [part.room]\ntype='space'\nsize='flex'\n[part.new]\ntype='shape'\nwidth=30\nheight=20\n\
        [part.end]\ntype='shape'\nwidth=50\nheight=20\n";
    for (n, wide) in [(1, 170.0), (3, 170.0), (5, 102.0), (40, 28.0)] {
        let mut d = Desk::new(src);
        d.apps = apps(n);
        d.active = Some(n);
        let first = if n == 40 { "p@7/line/tabs/tab:40" } else { "p@7/line/tabs/tab:1" };
        assert_eq!(d.node(first).rect.w, wide, "{n}");
        let (tabs, new, end) =
            (d.node("p@7/line/tabs").rect, d.node("p@7/line/new").rect, d.node("p@7/line/end").rect);
        assert!(tabs.right() <= new.x + 0.01 && end.right() == 600.0, "{n}: {tabs:?} {new:?} {end:?}");
    }
}

#[test]
fn no_open_windows_leave_no_hole() {
    let with = Desk::new(&(bar("content=['apps','a','z']") + APPS + TWO)).scene("b").body.rect;
    assert_eq!(with, Desk::new(&(bar(BOTH) + TWO)).scene("b").body.rect);
}

#[test]
fn meters_and_sliders_show_their_value() {
    let src = bar("content=['m','r','s']")
        + "[my]\nv=0.25\n[part.m]\ntype='meter'\nvalue='memory'\nwidth=40\nheight=4\n\
           [part.r]\ntype='meter'\nshape='ring'\nvalue='cpu'\n[part.s]\ntype='slider'\nvalue='my.v'\nwidth=100\nlabel='Size'\n";
    let d = Desk::new(&src);
    assert_eq!(d.node("b@7/m/~fill").rect.w, 10.0);
    let Art::Ring { value, .. } = d.node("b@7/r").art else { panic!() };
    assert_eq!(value, 0.5);
    assert_eq!(d.node("b@7/r").says, Some((Role::Text, "Processor load 50 per cent".into())));
    let s = d.node("b@7/s");
    assert_eq!(s.says, Some((Role::Slider(0.25), "Size".into())));
    assert_eq!(d.node("b@7/s/~knob").rect.cx(), 25.0);
    assert!(s.touch.h >= 20.0, "a thin line is hard to hit");
}

#[test]
fn nothing_changes_means_the_same_scene() {
    let mut d = Desk::new(&(bar("content=['apps','t']") + APPS + "[part.t]\ntext='{time:HH:mm}'\n"));
    d.apps = apps(3);
    let a = d.scene("b");
    d.data.time.second = 59;
    assert_eq!(a, d.scene("b"), "the seconds are not shown");
    d.data.time.minute = 1;
    assert_ne!(a, d.scene("b"));
}

#[test]
fn another_window_in_front_touches_two_buttons() {
    let mut d =
        Desk::new(&(bar("content=['apps']") + APPS + "[part.app.when.\"item.active\"]\nopacity=0.9\n"));
    d.apps = apps(4);
    d.active = Some(1);
    let a = d.node("b@7/apps");
    d.active = Some(2);
    let b = d.node("b@7/apps");
    let changed = a.kids.iter().zip(&b.kids).filter(|(a, b)| a != b).count();
    assert_eq!((a.kids.len(), changed), (4, 2));
}

#[test]
fn tiny_screens_and_huge_settings_do_not_break_it() {
    let src = "[panel.b]\nplace='P'\nmargin=400\npadding=200\ngap=200\ncontent=['apps','a','z']\n"
        .to_string()
        + APPS
        + TWO;
    for place in ["top", "left", "center", "mouse", "free"] {
        let mut d = Desk::new(&src.replace("'P'", &format!("'{place}'")));
        d.apps = apps(9);
        d.area.size = (50.0, 30.0);
        d.scene("b").body.walk(&mut |n| {
            let r = n.rect;
            assert!(
                [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()) && r.w >= 0.0 && r.h >= 0.0,
                "{place} {}",
                n.key
            );
        });
    }
}

#[test]
fn a_slider_shows_its_value_where_the_mouse_would_set_it() {
    let mut d = Desk::new(include_str!("../../../skins/toss/skin.toml"));
    d.session.my.insert("wild".into(), Val::Num(0.5));
    let n = d.node("ball@7/mood");
    let knob = n.kids.iter().find(|k| k.key.ends_with("~knob")).unwrap().rect;
    assert_eq!((n.rect.w, n.touch.w, knob.cx()), (154.0, 154.0, 77.0));
}

#[test]
fn all_of_the_knob_can_be_taken_at_both_ends() {
    let part = "[part.s]\ntype='slider'\nvalue='my.v'\nwidth=100\nheight=10\nknob=20\n[part.t]\ntext='x'\n";
    // In the middle of a panel, and hanging out of one without padding.
    for more in ["padding=5\ngap=12\ncontent=['t','s','t']", "padding=0\nclip=false\ncontent=['s']"] {
        for (v, side) in [(0.0, -1.0), (1.0, 1.0)] {
            let d = Desk::new(&format!("[panel.b]\nplace='bottom'\nmargin=20\n{more}\n[my]\nv={v}\n{part}"));
            let (s, n) = (d.scene("b"), d.node("b@7/s"));
            let end = if v > 0.0 { n.touch.right() } else { n.touch.x };
            let at = |away: f32| s.hit(end + side * away, n.touch.cy()).map(|n| n.key.clone());
            assert_eq!(at(9.0).as_deref(), Some("b@7/s"), "{more} at {v}");
            assert_ne!(at(11.0).as_deref(), Some("b@7/s"), "{more} at {v}: beside the knob");
            assert_eq!(n.touch.w, 100.0, "the way from 0 to 1 stays as long as it looks");
        }
    }
}

#[test]
fn a_long_text_stays_in_the_height_that_it_has() {
    let of = |height: &str| {
        let src = format!(
            "[panel.p]\nplace='free'\ncontent=['t']\n[part.t]\ntext='ab cd ef gh'\nwrap=true\nwidth=21\n{height}\n"
        );
        let Art::Text(t) = Desk::new(&src).node("p@7/t").art else { panic!() };
        t.lines.into_iter().map(|l| l.0).collect::<Vec<_>>()
    };
    assert_eq!(of(""), ["ab", "cd", "ef", "gh"]);
    assert_eq!(of("height=40"), ["ab", "cd ef gh"]);
    assert_eq!(of("height=80"), of(""));
    assert_eq!(of("height=5"), ["ab cd ef gh"], "one line is always there");
}

#[test]
fn a_grid_has_as_many_columns_as_fit() {
    let src = |w: u32| {
        format!(
            "[my]\nall=['a','b','c','d','e']\n[panel.p]\nwidth={w}\nheight=300\npadding=0\ncontent=['l']\n[part.l]\ntype='list'\nof='my.all'\n\
             each='t'\ndirection='grid'\ncolumns='fit'\ngap=10\nwidth='fill'\nheight='fill'\nscroll=true\n[part.t]\ntext='x'\nwidth=90\nheight=40\n"
        )
    };
    let at = |w: u32| {
        let d = Desk::new(&src(w));
        let mut all = vec![];
        d.node("p@7").walk(&mut |n| {
            if n.key.contains("/t:") {
                all.push((n.touch.x - d.node("p@7").rect.x, n.touch.y - d.node("p@7").rect.y));
            }
        });
        all
    };
    let two = at(200);
    assert_eq!([two[1], two[2], two[4]].map(|a| a.1), [0.0, 50.0, 100.0], "{two:?}");
    let four = at(430);
    assert_eq!([four[3], four[4]].map(|a| a.1), [0.0, 50.0], "{four:?}");
    // With room for more than there are, they do not spread out.
    let wide = at(990);
    assert!(wide[4].1 == 0.0 && wide[1].0 - wide[0].0 < 112.0, "{wide:?}");
    assert_eq!(at(60).len(), 5, "one column at least");
    assert!(parse(&src(200).replace("'fit'", "'many'")).is_err());
}
