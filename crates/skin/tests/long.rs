//! Lists that are longer than anybody can see at once: only what is near is made, and nobody notices.
mod common;
use common::*;
use reshell_skin::*;
use std::rc::Rc;
use std::time::Instant;

const SKIN: &str = "[permissions]\nfolders=['Desktop']\n[my]\nfind=''\n\
    [data.desk]\nfrom='folder'\nfolder='Desktop'\n\
    [panel.b]\nplace='top'\nwidth=200\nheight=100\npadding=0\nkeys=true\ncontent='files'\non.key.\"ctrl+a\"='choose all'\n\
    [part.files]\ntype='list'\nof='data.desk'\neach='file'\nmost=20000\nfind='my.find'\nchoose='click'\n\
    gap=2\nwidth='fill'\nheight='fill'\ndirection='column'\nscroll=true\n\
    [part.file]\ntype='row'\nheight=30\nwidth='fill'\ncontent='name'\non.click='open item'\n\
    [part.file.when.picked]\nopacity=0.5\n[part.name]\ntext='{item.name}'\n";
const LIST: &str = "b@7/files";

fn desk(src: &str, n: u64, gone: f32) -> Desk {
    let mut d = Desk::new(src);
    let one = |id: u64| {
        let text = |t: String| Val::Text(t);
        let r =
            Record::from([("id".into(), text(id.to_string())), ("name".into(), text(format!("file {id}")))]);
        (r, FileMark { id, file: format!("file {id}"), folder: false, stamp: [id, 0], ..Default::default() })
    };
    let (list, files) = (1..=n).map(one).unzip();
    d.session.hear("desk", &Rc::new(Answer { list, files, known: true, ..Default::default() }));
    d.session.scrolls.insert(LIST.into(), gone);
    d
}
fn key(n: u64) -> String {
    format!("{LIST}/file:{n}")
}
/// The entries that are made, with where they are in the list.
fn made(d: &Desk) -> Vec<(u64, Rect)> {
    let n = d.node(LIST);
    let id = |k: &Node| Some((k.key.strip_prefix(LIST)?.strip_prefix("/file:")?.parse().ok()?, k.rect));
    n.kids.iter().filter_map(id).collect()
}

#[test]
fn only_what_is_near_is_made() {
    let d = desk(SKIN, 20_000, 0.0);
    let n = d.node(LIST);
    assert_eq!(n.scroll, Some((0.0, 20_000.0 * 32.0 - 2.0 - 100.0)), "as far as with all of them");
    assert!(made(&d).len() < 12, "{}", made(&d).len());
    let d = desk(SKIN, 20_000, 320_000.0);
    let all = made(&d);
    assert!(all.len() < 14 && all.iter().any(|(n, r)| *n == 10_001 && r.y == 0.0), "{all:?}");
    let d = desk(SKIN, 20_000, f32::MAX);
    let (last, at) = made(&d).pop().unwrap();
    assert_eq!((last, at.bottom()), (20_000, 100.0));
}

#[test]
fn they_lie_where_they_would_in_a_short_one() {
    let grid = SKIN
        .replace("direction='column'", "direction='grid'\ncolumns='fit'")
        .replace("height=30\nwidth='fill'", "height=30\nwidth=60");
    for src in [SKIN, &grid] {
        for gone in [0.0, 40.0, 333.0] {
            let (short, long) = (made(&desk(src, 100, gone)), made(&desk(src, 1000, gone)));
            assert_eq!(short.len(), 100);
            let seen = |r: &Rect| r.bottom() > 0.0 && r.y < 100.0;
            let want: Vec<_> = short.into_iter().filter(|e| seen(&e.1)).collect();
            let got: Vec<_> = long.into_iter().filter(|e| seen(&e.1)).collect();
            assert!(!want.is_empty());
            assert_eq!(got, want, "{gone}");
        }
    }
}

#[test]
fn a_chosen_one_out_of_sight_is_still_meant() {
    let mut d = desk(SKIN, 5000, 0.0);
    d.session.choose(&d.skin, &key(4000), false, false);
    assert!(made(&d).iter().any(|e| e.0 == 4000));
    d.trigger(&key(4000), Trigger::Click, Instant::now());
    let [Effect::Open { file, .. }] = &d.session.effects()[..] else { panic!("it opens") };
    assert_eq!(file, "file 4000");
    d.session.choose_many(&d.skin, LIST, Pick::All);
    assert_eq!(d.session.shown_in(&d.skin, LIST).len(), 5000);
    assert!(d.session.is_on(&key(5000), "file", "chosen") && d.session.is_on(&key(2500), "file", "chosen"));
    assert!(made(&d).len() < 14, "chosen ones are not all made");
}

#[test]
fn what_is_typed_leaves_the_others_out() {
    let mut d = desk(SKIN, 5000, 0.0);
    d.session.my.insert("find".into(), Val::Text("file 4".into()));
    let all = made(&d);
    assert!(all.len() < 14 && all[0].0 == 4 && all[0].1.y == 0.0, "{all:?}");
    assert_eq!(d.node(&key(4)).look.opacity, 0.5, "the first one is picked");
    d.session.my.insert("find".into(), Val::Text("file 4999".into()));
    assert_eq!(made(&d).iter().map(|e| e.0).collect::<Vec<_>>(), [4999]);
}

#[test]
fn entries_of_many_sizes_are_made_one_by_one() {
    let own = SKIN.replace("height=30\n", "");
    assert_eq!(made(&desk(&own, 1000, 0.0)).len(), 500);
    // One that grows when the mouse is over it, too.
    let grows = format!("{SKIN}[part.file.when.hover]\nheight=60\n");
    assert_eq!(made(&desk(&grows, 1000, 0.0)).len(), 500);
}
