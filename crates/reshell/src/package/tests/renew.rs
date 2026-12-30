//! A new version takes the place of the old one, and nothing that the person has made goes with that.
use super::*;
use crate::package::{Older, older, update};

const MORE: &str = "name = 'Clock 2'\n[panel.a]\ncontent = ['b']\n[part.b]\ntext = 'y'\n";

fn version(v: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let about = ABOUT.replace("1.0", v);
    zip(&[&[("pack.toml", about.as_bytes())], files].concat())
}

impl Place {
    fn look(&self, all: &[u8], on: &[PathBuf]) -> Option<Older> {
        older(&read(all).unwrap(), &self.0.join("skins"), &self.0.join("own"), on).unwrap()
    }
    fn update(&self, all: &[u8]) -> Result<Vec<PathBuf>, String> {
        update(&read(all).unwrap(), &self.look(all, &[]).unwrap(), &self.0.join("own"))
    }
    fn text(&self, name: &str) -> Option<String> {
        std::fs::read(self.0.join(name)).ok().map(|b| String::from_utf8_lossy(&b).into())
    }
}

#[test]
fn a_new_version_takes_the_place_of_the_old_one() {
    let p = Place::new();
    let rose = ("themes/rose/theme.toml", COLOURS.as_bytes());
    let one = version("1.0", &[("skin.toml", CLOCK.as_bytes()), ("old.luau", b"-- 1"), ("a.png", PNG), rose]);
    let two = version("2.0", &[("skin.toml", MORE.as_bytes()), ("new.luau", b"-- 2"), ("A.png", PNG)]);
    let at = p.install(&one).unwrap();
    p.put("skins/neon/themes/mine/theme.toml", COLOURS);
    let old = p.look(&two, &[]).unwrap();
    assert_eq!((old.version(), old.folder()), ("1.0", &*p.0.join("skins/neon")));
    assert_eq!(old.changed, [""; 0], "a picture with a name in other letters is the same");
    assert_eq!(p.update(&two).unwrap(), at, "what is kept by its path goes on");
    // What the old one brought is gone with its folder, and a theme of the person's is not.
    assert_eq!(
        p.there().iter().map(|f| f.to_lowercase()).collect::<Vec<_>>(),
        ["a.png", "new.luau", "pack.toml", "skin.toml", "themes/mine/theme.toml"]
            .map(|f| format!("neon/{f}"))
    );
    assert!(!p.0.join("skins/neon/themes/rose").exists());
    assert_eq!(p.text("skins/neon/skin.toml").as_deref(), Some(MORE));
    assert!(!p.0.join("own/replaced").exists(), "nothing was changed, so nothing is kept");
    // The next one finds this one.
    assert_eq!(p.look(&one, &[]).unwrap().version(), "2.0");
}

#[test]
fn what_the_person_has_changed_is_kept() {
    let p = Place::new();
    let sound = ("skin.toml", CLOCK.as_bytes());
    p.install(&version("1.0", &[sound, ("run.luau", b"-- 1"), ("gone.luau", b"-- 1")])).unwrap();
    let mine = CLOCK.replace("'x'", "'mine'");
    p.put("skins/neon/skin.toml", &mine);
    p.put("skins/neon/gone.luau", "-- mine");
    // It stands where the new version has a file of its own.
    p.put("skins/neon/new.luau", "-- mine as well");
    p.put("own/replaced/neon-1-0/older.txt", "");
    let two = version("2.0", &[("skin.toml", MORE.as_bytes()), ("run.luau", b"-- 2"), ("new.luau", b"-- 2")]);
    let old = p.look(&two, &[]).unwrap();
    assert_eq!(old.changed, ["new.luau", "skin.toml", "gone.luau"]);
    assert_eq!(old.kept, p.0.join("own/replaced/neon-1-0-2"));
    p.update(&two).unwrap();
    assert_eq!(p.there(), ["new.luau", "pack.toml", "run.luau", "skin.toml"].map(|f| format!("neon/{f}")));
    let kept = |f: &str| p.text(&format!("own/replaced/neon-1-0-2/{f}"));
    assert_eq!(kept("skin.toml"), Some(mine));
    assert_eq!(kept("gone.luau").as_deref(), Some("-- mine"));
    assert_eq!(kept("new.luau").as_deref(), Some("-- mine as well"));
    assert_eq!(kept("run.luau").as_deref(), Some("-- 1"), "it is whole, so it still works");
    assert_eq!(p.look(&two, &[]).unwrap().changed, [""; 0]);
}

#[test]
fn a_file_that_cannot_be_replaced_leaves_the_old_version() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Place::new();
    let files = |t: &'static [u8]| [("a.luau", t), ("b.luau", t), ("skin.toml", CLOCK.as_bytes())];
    p.install(&version("1.0", &files(b"-- 1"))).unwrap();
    let before = p.there();
    let two = version("2.0", &[&files(b"-- 2")[..], &[("a new.luau", b"-- 2")]].concat());
    {
        let held = p.0.join("skins/neon/b.luau");
        let _held = std::fs::OpenOptions::new().read(true).share_mode(1).open(held).unwrap();
        let said = p.update(&two).unwrap_err();
        assert!(said.contains("the old version is there as before") && said.contains("b.luau"), "{said}");
    }
    assert_eq!(p.there(), before);
    for f in ["a.luau", "b.luau"] {
        assert_eq!(p.text(&format!("skins/neon/{f}")).as_deref(), Some("-- 1"), "{f}");
    }
    let old = p.look(&two, &[]).unwrap();
    assert_eq!((old.version(), old.changed.len()), ("1.0", 0));
    p.update(&two).unwrap();
    assert_eq!(p.text("skins/neon/b.luau").as_deref(), Some("-- 2"));
}

#[test]
fn only_what_was_installed_and_is_the_same_gets_updated() {
    let p = Place::new();
    let one = with(&[]);
    // It says that it is the same, but the person has made it, or got it in another way.
    p.put("skins/neon/pack.toml", ABOUT);
    p.put("skins/neon/skin.toml", CLOCK);
    assert_eq!(p.look(&one, &[]), None);
    let (second, third) = (p.install(&one).unwrap(), p.install(&one).unwrap());
    let place = |on: &[PathBuf]| p.look(&one, on).unwrap().folder().to_path_buf();
    assert_eq!(place(&[]), third[0].parent().unwrap(), "the last one");
    assert_eq!(place(&second), second[0].parent().unwrap(), "unless another one is on");
    let of = |about: String| zip(&[("pack.toml", about.as_bytes()), ("skin.toml", CLOCK.as_bytes())]);
    assert!(p.look(&of(ABOUT.replace("Neon", "NEON")), &[]).is_some());
    assert_eq!(p.look(&of(ABOUT.replace("Ann", "Bob")), &[]), None);
    assert_eq!(p.look(&of(ABOUT.replace("Neon", "Neon 2")), &[]), None);
    // With several skins, each has another path than the one that came alone.
    let pack = version("2.0", &[("clock/skin.toml", CLOCK.as_bytes())]);
    assert_eq!(p.look(&pack, &[]), None);
    std::fs::remove_dir_all(p.0.join("skins")).unwrap();
    assert_eq!(p.look(&one, &[]), None);
}

#[test]
fn a_pack_gets_an_icon_and_loses_it() {
    let p = Place::new();
    let clock = ("clock/skin.toml", CLOCK.as_bytes());
    let new = p.install(&version("1.0", &[clock])).unwrap();
    let icon = || packs::icon_of(&new[0]);
    assert_eq!(icon(), None);
    p.update(&version("1.1", &[clock, ("icon.png", PNG)])).unwrap();
    assert_eq!(icon(), Some(p.0.join("skins/neon/icon.png")));
    // One that the person has put there themselves is kept, like every other change.
    p.put("skins/neon/icon.png", [PNG, b"mine"].concat());
    let last = version("1.2", &[clock]);
    assert_eq!(p.look(&last, &[]).unwrap().changed, ["icon.png"]);
    p.update(&last).unwrap();
    assert_eq!(icon(), None);
    assert!(p.0.join("own/replaced/neon-1-1/icon.png").is_file());
}

#[test]
fn a_pack_loses_and_gets_skins() {
    let p = Place::new();
    let clock = CLOCK.as_bytes();
    p.install(&version("1.0", &[("clock/skin.toml", clock), ("dock/skin.toml", clock), ("dock/a.png", PNG)]))
        .unwrap();
    p.put("skins/neon/mine/skin.toml", CLOCK);
    let two = version("1.1", &[("clock/skin.toml", clock), ("tray/skin.toml", clock)]);
    let new = p.update(&two).unwrap();
    assert_eq!(new, ["clock", "tray"].map(|f| p.0.join("skins/neon").join(f).join("skin.toml")));
    let all = ["clock/skin.toml", "mine/skin.toml", "pack.toml", "tray/skin.toml"];
    assert_eq!(p.there(), all.map(|f| format!("neon/{f}")));
}

#[test]
fn a_skin_that_was_deleted_can_come_back_under_its_name() {
    let p = Place::new();
    let first = p.install(&with(&[])).unwrap();
    std::fs::remove_dir_all(first[0].parent().unwrap()).unwrap();
    assert_eq!(p.install(&with(&[])).unwrap(), first);
}
