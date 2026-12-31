//! Fonts in a package: where they may lie, and what is taken for one.
use super::*;
use crate::fonts::shape::tests::made_up;

const PACK: (&str, &[u8]) = ("pack.toml", ABOUT.as_bytes());
const SKIN: (&str, &[u8]) = ("clock/skin.toml", CLOCK.as_bytes());

#[test]
fn a_pack_brings_its_fonts() {
    let p = Place::new();
    let font = made_up();
    p.put("from/clock/skin.toml", format!("font = 'Neon Sans'\n{}", &CLOCK["name = 'Clock'\n".len()..]));
    p.put("from/clock/Own.ttf", &font);
    p.put("from/fonts/Neon.otf", &font);
    p.put("from/fonts/OFL.txt", "What others may do with it.");
    p.put("from/fonts/Neon.woff2", "x");
    p.put("from/fonts/cat.png", PNG);
    let (bytes, left_out) = packed(&p.0.join("from"), &about(), &|_| None).unwrap();
    assert_eq!(left_out, ["fonts/Neon.woff2", "fonts/cat.png"]);
    let got = read(&bytes).unwrap();
    assert!(got.several && got.skins.len() == 1, "the folder with the fonts is no skin");
    assert_eq!(got.fonts(), ["Neon.otf", "Own.ttf"]);
    let told = got.told();
    assert!(told.contains("It brings fonts, which only it uses: Neon.otf, Own.ttf\n"), "{told}");
    // These two have no name in them.
    assert!(told.contains("\"Neon Sans\", which is not in the package"), "{told}");
    p.install(&bytes).unwrap();
    assert!(p.there().contains(&"neon/fonts/Neon.otf".into()), "{:?}", p.there());
}

#[test]
fn a_skin_alone_has_its_fonts_beside_it() {
    let font = made_up();
    let got = read(&with(&[("Neon.TTF", &font), ("OFL.txt", b"Yes")])).unwrap();
    assert_eq!(got.fonts(), ["Neon.TTF"]);
    assert!(refused(&with(&[("fonts/Neon.ttf", &font)])).contains("no skin needs"));
    assert!(read(&with(&[])).unwrap().fonts().is_empty());
}

#[test]
fn only_real_fonts_are_taken_and_only_where_they_belong() {
    let font = made_up();
    for (bytes, says) in [
        (&b"MZ\x90\0 a program"[..], "a.ttf is damaged, or no font"),
        (&font[..font.len() - 1], "damaged"),
        (b"ttcf and more", "several fonts"),
        (b"", "damaged"),
    ] {
        let e = refused(&with(&[("a.ttf", bytes)]));
        assert!(e.contains(says), "{e}");
    }
    let large = vec![0; (16 << 20) + 1];
    assert!(refused(&with(&[("a.otf", &large)])).contains("larger than 16384 KB"));
    // Nothing else hides beside the fonts.
    for odd in ["fonts/a.luau", "fonts/a.png", "fonts/more/a.ttf", "fonts/a.exe"] {
        assert!(refused(&zip(&[PACK, SKIN, (odd, PNG)])).contains("no skin needs"), "{odd}");
    }
    // A skin that was called like that before there were fonts still is one.
    let old = zip(&[PACK, SKIN, ("fonts/skin.toml", CLOCK.as_bytes()), ("fonts/a.png", PNG)]);
    assert_eq!(read(&old).unwrap().skins.len(), 2);
    assert!(refused(&zip(&[PACK, ("fonts/a.ttf", &font)])).contains("no skin in it"));
}
