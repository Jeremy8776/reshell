//! What goes into a package comes out of it, and what a stranger may have put there does not.
mod fonts;
mod renew;

use super::install::install;
use super::make::packed;
use super::*;
use crate::own::packs;
use reshell_files::Zip;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nand more";
const ABOUT: &str = "name='Neon'\nauthor='Ann'\nversion='1.0'\nlicence='MIT'";
const CLOCK: &str = "name = 'Clock'\n[panel.a]\ncontent = ['b']\n[part.b]\ntext = 'x'\n";
const COLOURS: &str = "[colors]\nink = '#102030'\n";

/// Gone at the end.
struct Place(PathBuf);
impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Place {
    fn new() -> Place {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let one = NEXT.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("reshell-package-{}-{one}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("skins")).unwrap();
        Place(p)
    }
    fn put(&self, name: &str, bytes: impl AsRef<[u8]>) {
        let f = self.0.join(name);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, bytes).unwrap();
    }
    fn install(&self, all: &[u8]) -> Result<Vec<PathBuf>, String> {
        install(&read(all)?, &self.0.join("skins"), &self.0.join("own"))
    }
    /// All files among the skins.
    fn there(&self) -> Vec<String> {
        fn look(at: &Path, name: &str, out: &mut Vec<String>) {
            for e in std::fs::read_dir(at).unwrap().flatten() {
                let its = format!("{name}{}", e.file_name().to_string_lossy());
                if e.path().is_dir() { look(&e.path(), &format!("{its}/"), out) } else { out.push(its) }
            }
        }
        let mut out = vec![];
        look(&self.0.join("skins"), "", &mut out);
        out.sort();
        out
    }
}

fn zip(all: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = Zip::new(Cursor::new(vec![]));
    for (name, bytes) in all {
        z.file(name, (33, 0), bytes.len() as u64, &mut &bytes[..], &mut |_| true).unwrap();
    }
    z.end().unwrap().into_inner()
}
/// A sound one with this beside it.
fn with(more: &[(&str, &[u8])]) -> Vec<u8> {
    let sound = [("pack.toml", ABOUT.as_bytes()), ("skin.toml", CLOCK.as_bytes())];
    zip(&[&sound[..], more].concat())
}
fn refused(all: &[u8]) -> String {
    read(all).err().expect("it was taken")
}
fn about() -> Pack {
    Pack::parse(ABOUT).unwrap()
}

#[test]
fn a_skin_goes_in_and_comes_out() {
    let p = Place::new();
    p.put("from/skin.toml", CLOCK);
    p.put("from/run.luau", "-- nothing");
    p.put("from/my cat.png", PNG);
    p.put("from/themes/rose/theme.toml", COLOURS);
    p.put("from/README.md", "Hello");
    for odd in ["drawing.psd", "run.exe", "old/skin.toml", "themes/rose/run.dll", "desktop.ini"] {
        p.put(&format!("from/{odd}"), "x");
    }
    let make = || packed(&p.0.join("from"), &about(), &|_| Some(PNG.into())).unwrap();
    let (bytes, left_out) = make();
    assert_eq!(left_out, ["desktop.ini", "drawing.psd", "old/skin.toml", "run.exe", "themes/rose/run.dll"]);
    assert_eq!(make().0, bytes, "the same folder gives the same package");
    let got = read(&bytes).unwrap();
    assert!(!got.several && got.skins.len() == 1 && got.picture(&got.skins[0]) == Some(PNG));
    assert_eq!((&got.pack.name[..], &got.skins[0].name()[..]), ("Neon", "Clock"));
    assert_eq!(got.pack.reshell, Version::mine().to_string());
    let new = p.install(&bytes).unwrap();
    assert_eq!(new, [p.0.join("skins/neon/skin.toml")]);
    let all = [
        "README.md",
        "my cat.png",
        "pack.toml",
        "preview.png",
        "run.luau",
        "skin.toml",
        "themes/rose/theme.toml",
    ];
    assert_eq!(p.there(), all.map(|f| format!("neon/{f}")));
    assert_eq!(std::fs::read_to_string(&new[0]).unwrap(), CLOCK);
}

#[test]
fn a_pack_goes_in_and_comes_out() {
    let p = Place::new();
    for f in ["clock", "dock"] {
        p.put(&format!("from/{f}/skin.toml"), CLOCK);
    }
    p.put("from/clock/preview.png", PNG);
    p.put("from/themes/rose/theme.toml", COLOURS);
    // The new one says what it is, whatever stood there.
    p.put("from/pack.toml", "name = 'Old'");
    p.put("from/no skin/a.png", PNG);
    p.put("from/icon.png", PNG);
    p.put("from/other.png", PNG);
    let (bytes, left_out) = packed(&p.0.join("from"), &about(), &|_| None).unwrap();
    assert_eq!(left_out, ["no skin/a.png", "other.png"], "of pictures beside the skins only the icon");
    let got = read(&bytes).unwrap();
    let folders: Vec<&str> = got.skins.iter().map(|s| &s.folder[..]).collect();
    assert!(got.several && folders == ["clock", "dock"]);
    assert!(got.picture(&got.skins[0]).is_some() && got.picture(&got.skins[1]).is_none());
    let new = p.install(&bytes).unwrap();
    assert_eq!(new, ["clock", "dock"].map(|f| p.0.join("skins/neon").join(f).join("skin.toml")));
    assert_eq!(packs::group_of(&new[0]), packs::Group::Pack("Neon, by Ann".into()));
    assert_eq!(got.icon(), Some(PNG));
    assert_eq!(packs::icon_of(&new[1]), Some(p.0.join("skins/neon/icon.png")));
}

/// It is a matter of its maker, and a Reshell that does not know it would refuse the package.
#[test]
fn what_a_skin_was_made_from_stays_out_without_a_word() {
    let p = Place::new();
    for f in ["one/", "pack/clock/", "pack/base/"] {
        p.put(&format!("{f}skin.toml"), CLOCK);
    }
    for f in ["one/", "pack/clock/"] {
        p.put(&format!("{f}base/base.toml"), "format = 1");
        p.put(&format!("{f}base/skin.toml"), CLOCK);
        p.put(&format!("{f}base/conflicts.txt"), "x");
        p.put(&format!("{f}base/themes/mint/theme.toml"), COLOURS);
    }
    let (bytes, left_out) = packed(&p.0.join("one"), &about(), &|_| None).unwrap();
    assert_eq!((read(&bytes).unwrap().skins.len(), left_out.len()), (1, 0), "{left_out:?}");
    // A skin of a pack can be called like that.
    let (bytes, left_out) = packed(&p.0.join("pack"), &about(), &|_| None).unwrap();
    let got = read(&bytes).unwrap();
    let folders: Vec<&str> = got.skins.iter().map(|s| &s.folder[..]).collect();
    assert_eq!((folders, left_out.len()), (vec!["base", "clock"], 0), "{left_out:?}");
    assert!(got.files.keys().all(|n| !n.contains("base/base")), "{:?}", got.files.keys());
}

#[test]
fn the_icon_of_a_pack_is_a_picture_or_it_is_refused() {
    let of = |icon: &[u8]| {
        zip(&[("pack.toml", ABOUT.as_bytes()), ("icon.png", icon), ("clock/skin.toml", CLOCK.as_bytes())])
    };
    assert_eq!(read(&of(PNG)).unwrap().icon(), Some(PNG));
    assert!(refused(&of(b"GIF89a")).contains("icon.png is not what its name says"));
    // A skin that comes alone can have a picture of that name, and it stands for nothing.
    assert_eq!(read(&with(&[("icon.png", PNG)])).unwrap().icon(), None);
}

#[test]
fn nothing_leads_out_of_its_folder() {
    for name in [
        "../skin.toml",
        "../../evil.luau",
        "/evil.luau",
        "a/../../evil.luau",
        "..\\evil.luau",
        "\\evil.luau",
        "C:\\evil.luau",
        "C:/evil.luau",
        "C:evil.luau",
        "evil.luau:stream",
        "themes/../evil.luau",
        "themes/./theme.toml",
        "themes//theme.toml",
        "./evil.luau",
        "\\\\server\\share\\a.png",
        "%TEMP%/a.png",
        "themes/a/../theme.toml",
    ] {
        assert!(refused(&with(&[(name, b"x")])).contains("no skin needs"), "{name}");
    }
}

#[test]
fn no_name_means_something_else_to_windows() {
    for name in [
        "con.png",
        "NUL.luau",
        "com1.png",
        "LPT9.png",
        "com\u{b9}.png",
        "aux .png",
        "a.luau.",
        "a.luau ",
        " a.png",
        ".a.png",
        "a\u{202e}gnp.png",
        "a\0.png",
        "a\n.png",
        "a?.png",
        "a*.png",
        "a|b.png",
        "themes/con/theme.toml",
        "conin$.png",
    ] {
        assert!(!rules::belongs(name, false), "{name:?}");
    }
    assert!(!rules::belongs(&format!("{}.png", "a".repeat(80)), false));
    for name in [
        "my cat (2).png",
        "häuser.jpg",
        "console.luau",
        "common.png",
        "com10.png",
        "a.b.luau",
        "Licence",
        "README.txt",
    ] {
        assert!(rules::belongs(name, false), "{name}");
    }
}

#[test]
fn only_what_a_skin_needs_is_taken() {
    for name in [
        "run.exe",
        "run.dll",
        "a.lnk",
        "a.url",
        "a.bat",
        "a.ps1",
        "a.html",
        "noending",
        "readme.exe",
        "readme.txt.exe",
        "sub/a.png",
        "themes/theme.toml",
        "themes/a/b/theme.toml",
        "themes/a/x.luau",
        "settings.toml",
        // A skin never brings a program along, and no list of what to run either.
        "helper.toml",
        "helpers/gpu/helper.toml",
        "themes/a/helper.toml",
        "gpu.py",
        "Skin.toml",
        "desktop.ini",
    ] {
        assert!(refused(&with(&[(name, b"x")])).contains("no skin needs"), "{name}");
    }
    // A name says what is inside, and it has to be true.
    for (name, bytes) in
        [("a.png", &b"MZ\x90"[..]), ("a.jpg", PNG), ("a.luau", b"\xff\xfe"), ("README", b"a\0b")]
    {
        assert!(refused(&with(&[(name, bytes)])).contains("not what its name says"), "{name}");
    }
    assert!(refused(&with(&[("a.png", PNG), ("A.PNG", PNG)])).contains("twice"));
    assert!(refused(&with(&[("skin.toml", b"")])).contains("twice"));
}

#[test]
fn a_drawing_goes_through_the_check_of_the_format() {
    let of = |drawing: &str| with(&[("heart.svg", drawing.as_bytes())]);
    let made = read(&of("<svg viewBox='0 0 1 1'><path d='M0 0h1v1z'/></svg>"));
    assert!(made.is_ok(), "{:?}", made.err());
    // Also when no skin shows it: the file would lie on the disk, and a browser does what is in it.
    let told = refused(&of("<svg viewBox='0 0 1 1'>\n<script>x()</script></svg>"));
    assert!(
        told.contains("heart.svg cannot be used") && told.contains("line 2: <script> is not allowed"),
        "{told}"
    );
    assert!(refused(&of("PNG")).contains("no SVG drawing"));
    let large = format!("<svg viewBox='0 0 1 1'><!--{}--></svg>", " ".repeat(1 << 20));
    assert!(refused(&of(&large)).contains("larger than 1024 KB"));
    assert!(!rules::belongs("themes/ice/a.svg", false), "a theme has only photos");
}

#[test]
fn too_much_is_refused_before_it_is_unpacked() {
    let nothing = vec![0; 17 << 20];
    // A few KB that would become many MB.
    let one = with(&[("a.luau", &nothing[..300 << 10])]);
    assert!(one.len() < 4000 && refused(&one).contains("larger than 256 KB"));
    assert!(refused(&with(&[("a.png", &nothing)])).contains("larger than 16384 KB"));
    let names: Vec<String> = (0..5).map(|i| format!("{i}.png")).collect();
    let five: Vec<_> = names.iter().map(|n| (&n[..], &nothing[..16 << 20])).collect();
    assert!(refused(&with(&five)).contains("more than 64 MB"));
    let names: Vec<String> = (0..rules::MOST_FILES).map(|i| format!("{i}.png")).collect();
    let many: Vec<_> = names.iter().map(|n| (&n[..], PNG)).collect();
    assert!(refused(&with(&many)).contains("600 is the most"));
}

#[test]
fn it_has_to_say_what_it_is_and_work() {
    let of =
        |about: &str, skin: &str| zip(&[("pack.toml", about.as_bytes()), ("skin.toml", skin.as_bytes())]);
    assert!(read(&of(ABOUT, CLOCK)).is_ok());
    assert!(refused(&zip(&[("skin.toml", CLOCK.as_bytes())])).contains("no pack.toml"));
    assert!(refused(&of("name='Neon'", CLOCK)).contains("author"));
    assert!(refused(&of(&format!("format=2\n{ABOUT}\nmood='x'"), CLOCK)).contains("newer Reshell"));
    assert!(refused(&of(&format!("{ABOUT}\nreshell='999.0.0'"), CLOCK)).contains("needs Reshell 999.0.0"));
    assert!(refused(&of(&format!("{ABOUT}\nreshell='soon'"), CLOCK)).contains("no version"));
    assert!(refused(&of(ABOUT, "[panel.a]\nplace='up'")).contains("the skin has mistakes"));
    assert!(refused(&with(&[("themes/a/theme.toml", b"x = 1")])).contains("the theme themes/a/theme.toml"));
    assert!(refused(&zip(&[("pack.toml", ABOUT.as_bytes())])).contains("no skin"));
    let half = [("pack.toml", ABOUT.as_bytes()), ("a/skin.toml", CLOCK.as_bytes()), ("b/x.png", PNG)];
    assert!(refused(&zip(&half)).contains("no skin.toml in b"));
    for text in [&b""[..], b"PK", b"no zip at all, but long enough to be one if it wanted"] {
        assert!(refused(text).contains("no ZIP file"));
    }
}

#[test]
fn it_never_takes_the_place_of_anything() {
    let p = Place::new();
    p.put("skins/neon/skin.toml", "mine");
    let sound = with(&[]);
    assert_eq!(p.install(&sound).unwrap(), [p.0.join("skins/neon-2/skin.toml")]);
    assert_eq!(p.install(&sound).unwrap(), [p.0.join("skins/neon-3/skin.toml")]);
    assert_eq!(std::fs::read_to_string(p.0.join("skins/neon/skin.toml")).unwrap(), "mine");
    // Nor does it look like one that comes with Reshell, also when that is not there.
    let as_dock = ABOUT.replace("Neon", "Dock");
    let dock = zip(&[("pack.toml", as_dock.as_bytes()), ("skin.toml", CLOCK.as_bytes())]);
    assert_eq!(p.install(&dock).unwrap(), [p.0.join("skins/dock-2/skin.toml")]);
}

#[test]
fn what_was_said_about_another_skin_does_not_count_for_it() {
    // A skin called that was deleted. What the person allowed, filled in and switched on is still there.
    for (file, text) in [
        ("permissions.toml", r#"folder = "C:\\Reshell\\Skins\\Neon""#),
        ("answers.toml", r"skin = 'c:\reshell\skins\neon\skin.toml'"),
        ("settings.toml", r#"skins = ["C:/Reshell/skins/neon/clock/skin.toml"]"#),
    ] {
        let p = Place::new();
        p.put(&format!("own/{file}"), text);
        assert_eq!(p.install(&with(&[])).unwrap(), [p.0.join("skins/neon-2/skin.toml")], "{file}");
    }
    let p = Place::new();
    p.put("own/permissions.toml", r#"folder = "C:\\Reshell\\skins\\neon-blue""#);
    assert_eq!(p.install(&with(&[])).unwrap(), [p.0.join("skins/neon/skin.toml")]);
}

#[test]
fn its_folder_has_a_plain_name() {
    let p = Place::new();
    for (name, folder) in [
        ("Neon: \"Blue\" ../..", "neon-blue"),
        ("Con", "skin-con"),
        ("Themes", "skin-themes"),
        ("Fonts", "skin-fonts"),
        ("時計", "skin"),
    ] {
        let pack = Pack { name: name.into(), ..about() };
        let made = zip(&[("pack.toml", pack.write().as_bytes()), ("skin.toml", CLOCK.as_bytes())]);
        assert_eq!(p.install(&made).unwrap(), [p.0.join("skins").join(folder).join("skin.toml")]);
    }
    let named = |name: &str, version: &str| {
        file_name(&Pack { name: name.into(), version: version.into(), ..about() })
    };
    assert_eq!(named("Neon", "1.0"), "Neon_1.0.reskin");
    assert_eq!(named("..\\a/b: c", "2 beta"), "a-b--c_2-beta.reskin");
}

#[test]
fn it_says_what_each_skin_will_ask_for() {
    let wants = "[permissions]\nlaunch=true\nfolders=['Desktop']\nweb=['a.example']\n[data.d]\nfrom='folder'\nfolder='Desktop'\n";
    let skin = format!("{wants}{CLOCK}").replace("name = 'Clock'\n", "");
    let made =
        zip(&[("pack.toml", ABOUT.as_bytes()), ("skin.toml", format!("name='Clock'\n{skin}").as_bytes())]);
    let p = read(&made).unwrap();
    assert_eq!(p.skins[0].wants(), Wish::all(p.skins[0].live.skin())[0].lines());
    assert!(p.skins[0].online().unwrap().contains("the names of your files"));
    let told = p.told();
    assert!(told.starts_with("Neon, by Ann\nVersion 1.0, licence: MIT\n"), "{told}");
    assert!(told.contains("It will ask to") && told.contains("a.example"), "{told}");
    assert!(read(&with(&[])).unwrap().told().contains("It asks for nothing."));
}

#[test]
fn all_that_come_with_reshell_can_be_passed_on() {
    let skins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
    for s in std::fs::read_dir(skins).unwrap().flatten() {
        let (bytes, left_out) = packed(&s.path(), &about(), &|_| None).unwrap();
        let made = read(&bytes).unwrap_or_else(|e| panic!("{}: {e}", s.path().display()));
        assert_eq!((made.skins.len(), left_out.len()), (1, 0), "{}: {left_out:?}", s.path().display());
        made.try_out().unwrap();
    }
}
