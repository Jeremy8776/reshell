//! With the fonts that come with Windows, copied as a skin would bring them.
use super::*;
use reshell_skin::{Align, parse};
use std::path::Path;

fn place(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("reshell-fonts-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn windows_font(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts").join(name)
}

fn skin(font: &str) -> Skin {
    parse(&format!("font = '{font}'\n")).unwrap()
}

/// With another name for the family in it, as long as "Arial". `None`: this Windows has no Arial.
fn renamed(to: &str) -> Option<Vec<u8>> {
    let mut b = std::fs::read(windows_font("arial.ttf")).ok()?;
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    for (old, new) in [(wide("Arial"), wide(to)), (b"Arial".to_vec(), to.as_bytes().to_vec())] {
        for at in 0..b.len() - old.len() {
            if b[at..].starts_with(&old) {
                b[at..at + new.len()].copy_from_slice(&new);
            }
        }
    }
    Some(b)
}

fn said(face: Typeface) -> Text {
    Text {
        lines: vec![("Wide open".into(), rect(0.0, 0.0, 120.0, 30.0))],
        size: 20.0,
        weight: 400,
        face,
        align: Align::At(0.0, 0.5),
        spread: vec![],
        shadow: None,
        outline: None,
        scroll: 0.0,
        caret: None,
        selected: None,
    }
}

#[test]
fn a_skin_that_names_no_font_reads_and_makes_nothing() {
    let folder = place("none");
    std::fs::write(folder.join("a.ttf"), "no font at all").unwrap();
    let l = Lettering::new(folder.join("skin.toml"));
    l.follow(&skin(""));
    assert!(l.setter.get().is_none() && l.bad().is_empty() && l.plain(&Typeface::default()));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn two_skins_have_different_fonts_of_the_same_name() {
    let _queue = crate::ready().unwrap();
    let (Some(narrow), Ok(other)) = (renamed("Zzyxa"), std::fs::read(windows_font("ariblk.ttf"))) else {
        return;
    };
    let gfx = crate::paint::painter().unwrap();
    let make = |name: &str, bytes: &[u8]| {
        let folder = place(name);
        std::fs::write(folder.join("one.ttf"), bytes).unwrap();
        let l = Lettering::new(folder.join("skin.toml"));
        (l, folder)
    };
    let (a, there) = make("a", &narrow);
    let (b, here) = make("b", &other);
    let of = |l: &Lettering, name: &str| {
        l.follow(&skin(name));
        l.measure(&gfx, "Wide open", 40.0, 400, &Typeface::default()).0
    };
    let first = of(&a, "Zzyxa");
    assert!(a.missing(&skin("Zzyxa")).is_empty() && a.brings.get());
    // The other skin does not have it, and Windows never heard of it.
    assert_eq!(b.missing(&skin("Zzyxa")), ["Zzyxa"]);
    assert_ne!(of(&b, ""), first);
    // Now it does, and it is another one.
    b.forget();
    std::fs::write(here.join("one.ttf"), renamed("Zzyxa").unwrap()).unwrap();
    assert!((of(&b, "Zzyxa") - first).abs() < 0.01);
    // Another version of the skin with the same files reads none of them again.
    let read = a.own.borrow().with("Zzyxa").cloned();
    a.forget();
    a.follow(&skin("Zzyxa"));
    assert!(read.is_some() && a.own.borrow().with("Zzyxa").cloned() == read);
    // Gone with its file.
    a.forget();
    std::fs::remove_file(there.join("one.ttf")).unwrap();
    assert_eq!(a.missing(&skin("Zzyxa")), ["Zzyxa"]);
    std::fs::remove_dir_all(there).unwrap();
    std::fs::remove_dir_all(here).unwrap();
}

#[test]
fn a_pack_has_fonts_for_all_of_its_skins_and_the_nearest_one_counts() {
    let _queue = crate::ready().unwrap();
    let Some(font) = renamed("Zzyxb") else { return };
    let root = place("pack");
    let pack = root.join("skins").join("neon");
    std::fs::create_dir_all(pack.join("clock")).unwrap();
    std::fs::create_dir_all(pack.join("fonts")).unwrap();
    std::fs::write(pack.join("fonts").join("b.ttf"), &font).unwrap();
    std::fs::write(pack.join("fonts").join("broken.otf"), "nothing").unwrap();
    let file = pack.join("clock").join("skin.toml");
    let l = Lettering::new(file.clone());
    assert!(l.missing(&skin("zzyxB")).is_empty(), "in any spelling");
    assert_eq!(l.bad(), ["broken.otf is damaged, or no font"]);
    assert_eq!(l.own.borrow().count(), 1);
    std::fs::write(pack.join("clock").join("b.ttf"), &font).unwrap();
    l.forget();
    l.follow(&skin("Zzyxb"));
    assert_eq!(l.own.borrow().count(), 2);
    // The watcher knows both, so a new version of either is seen.
    let known = crate::watch::folder(&file).pictures;
    assert!(known.contains_key("b.ttf") && known.contains_key("fonts/b.ttf"), "{known:?}");
    let own = own::folders(Path::new("C:/x/skins/dock/skin.toml"));
    assert_eq!(own, [PathBuf::from("C:/x/skins/dock")], "a skin that is in no pack has one place");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn slanted_and_spaced_letters_take_the_room_that_they_need() {
    let _queue = crate::ready().unwrap();
    let gfx = crate::paint::painter().unwrap();
    let l = Lettering::new("skin.toml".into());
    l.follow(&skin(""));
    let wide = |f: Typeface| l.measure(&gfx, "Wide open", 20.0, 400, &f);
    let plain = wide(Typeface::default());
    let spaced = wide(Typeface { spacing: 3.0, ..Default::default() });
    assert!((spaced.0 - plain.0 - 24.0).abs() < 0.1, "eight gaps: {spaced:?} {plain:?}");
    let slanted = wide(Typeface { italic: true, ..Default::default() });
    assert!((plain.0..plain.0 + 12.0).contains(&slanted.0), "{slanted:?} {plain:?}");
    assert!((slanted.1 - plain.1).abs() < 0.1);
}

#[test]
fn a_shadow_and_an_outline_are_larger_than_the_part() {
    let _queue = crate::ready().unwrap();
    let gfx = crate::paint::painter().unwrap();
    let l = Lettering::new("skin.toml".into());
    l.follow(&skin(""));
    let mut t = said(Typeface::default());
    assert!(l.under(&gfx, &t, (120.0, 30.0), 1.5).is_none());
    t.shadow = Some(Cast { x: 4.0, y: 2.0, blur: 10.0 });
    t.outline = Some(2.0);
    let u = l.under(&gfx, &t, (120.0, 30.0), 1.5).unwrap();
    assert!(u.by == (4.0, 2.0) && (u.margin * 1.5).fract() < 1e-3 && u.margin >= 17.0);
    let (soft, line) = (u.shadow.unwrap().0, u.outline.unwrap().0);
    // Nothing reaches the edge, so nothing is cut off there.
    for m in [&soft, &line] {
        let edge = |i: usize| i < m.w || i >= m.w * (m.h - 1) || i.is_multiple_of(m.w) || i % m.w == m.w - 1;
        assert!(m.px.iter().enumerate().all(|(i, a)| *a == 0 || !edge(i)));
    }
    let covered = |m: &soft::Mask| m.px.iter().filter(|a| **a > 0).count();
    assert!(covered(&soft) > covered(&line) && covered(&line) > 1000);
}
