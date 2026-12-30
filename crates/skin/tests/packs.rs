//! The packs of this project that do not come with Reshell: that their themes fit every skin, and that all of it can be read.
use reshell_skin::*;
use std::path::{Path, PathBuf};

fn packs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}
/// The files with this name in the folders of this one, with the names of their folders.
fn all(place: &Path, name: &str) -> Vec<(String, String)> {
    let folders = std::fs::read_dir(place).unwrap().map(|e| e.unwrap().path());
    let mut files: Vec<PathBuf> = folders.map(|f| f.join(name)).filter(|f| f.is_file()).collect();
    files.sort();
    let named = |f: &PathBuf| f.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    files.iter().map(|f| (named(f), std::fs::read_to_string(f).unwrap())).collect()
}
/// One colour on another as a single one, both of which may let light through.
fn laid(top: Color, below: Color) -> Color {
    let a = top.a + below.a * (1.0 - top.a);
    let mix = |t: f32, b: f32| (t * top.a + b * below.a * (1.0 - top.a)) / a;
    Color { r: mix(top.r, below.r), g: mix(top.g, below.g), b: mix(top.b, below.b), a }
}

/// What lies on another part of a stack is not looked at, and the frost is such a part. So it is taken out here, and the ground
/// is tried without its light, as at the bottom, and with it. In a theme of the pack that is all of the light. In one for all skins,
/// which does not know the frost, it is what is left of it in the middle. The grain is a little white everywhere, see
/// tools/make-frost.py.
const GRAIN: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.036 };
const FROST: &str = "content = [\"film\", \"grain\", \"sheet\"]";

#[test]
fn frosted_glass_can_be_read_in_every_theme() {
    let pack = packs().join("frosted-glass");
    let skins = all(&pack, "skin.toml");
    let own = all(&pack.join("themes"), "theme.toml");
    assert_eq!((skins.len(), own.len()), (9, 6));
    let read =
        |t: &(String, String)| (t.0.clone(), Theme::parse(&t.1).unwrap_or_else(|p| panic!("{}\n{p}", t.0)));
    let own: Vec<(String, Theme)> = own.iter().map(read).collect();
    let for_all: Vec<(String, Theme)> =
        all(&packs().join("../themes"), "theme.toml").iter().map(read).collect();
    let mut wrong = vec![];
    for (skin, text) in &skins {
        let plain = parse(text).unwrap_or_else(|p| panic!("{skin}\n{p}"));
        for (name, theme) in &own {
            for c in plain.colors.keys() {
                assert!(theme.colors.contains_key(c), "{name} forgets {c}, which {skin} has");
            }
        }
        let text = text.replace(FROST, "content = [\"sheet\"]");
        let none = [("its own".to_string(), Theme::default())];
        let its = none.iter().chain(&own).map(|t| (t, 1.0));
        for ((name, theme), light) in its.chain(for_all.iter().map(|t| (t, 0.5))) {
            let colors = parse_under(&text, &theme.colors).unwrap().colors;
            for frost in [false, true] {
                let mut theme = theme.colors.clone();
                if frost && let Some(sheen) = colors.get("sheen") {
                    theme.insert(
                        "paper".into(),
                        laid(GRAIN, laid(sheen.alpha(sheen.a * light), colors["paper"])),
                    );
                }
                for f in faint(&parse_under(&text, &theme).unwrap()) {
                    wrong.push(format!("{skin}, {name}, frost {frost}: {f:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} are hard to read:\n{}", wrong.len(), wrong.join("\n"));
}
