//! A copy, its base, and what happens when the base gets better.
use super::command::{Went, go};
use super::find::{Changed, State, look};
use super::plan::plan;
use super::record::CONFLICTS;
use super::*;
use crate::own::{packs, save};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const DOCK: &str = "\
name = 'Dock'

[panel.bar]
width = 40
script = 'x.luau'
content = ['clock']

[part.clock]
text = 'x'
color = '#102030'
";
const SCRIPT: &str = "my.n = 1\n\nfunction hit()\nend\n";

/// A folder with skins and Reshell's own files. Gone at the end.
struct Place(PathBuf);
impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Place {
    /// With the skin `dock`, as if it had come with Reshell.
    fn new() -> Place {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let one = NEXT.fetch_add(1, Ordering::Relaxed);
        let p = Place(std::env::temp_dir().join(format!("reshell-base-{}-{one}", std::process::id())));
        let _ = std::fs::remove_dir_all(&p.0);
        for (f, text) in [("skin.toml", DOCK), ("x.luau", SCRIPT), ("cat.png", "one"), ("preview.png", "p")] {
            p.put(&format!("skins/dock/{f}"), text);
        }
        p.put("skins/dock/themes/mint/theme.toml", "[colors]\nink = '#102030'\n");
        p
    }
    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn put(&self, name: &str, text: &str) {
        std::fs::create_dir_all(self.at(name).parent().unwrap()).unwrap();
        std::fs::write(self.at(name), text).unwrap();
    }
    fn change(&self, name: &str, from: &str, to: &str) {
        let text = self.get(name).unwrap();
        assert!(text.contains(from), "{text}");
        self.put(name, &text.replace(from, to));
    }
    fn get(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.at(name)).ok()
    }
    fn copy(&self, skin: &str) -> PathBuf {
        save::copy(&self.at(skin).join("skin.toml")).unwrap()
    }
    /// `reshell --base` with the skin `dock-mine`, or another one.
    fn run(&self, skin: &str, what: What) -> (Result<Went, String>, String) {
        let mut said = String::new();
        let went = go(&self.at(skin), &what, &self.at("own"), &mut |t| said += &format!("{t}\n"));
        (went, said)
    }
    fn update(&self) -> String {
        let (went, said) = self.run("skins/dock-mine", What::Update);
        assert_eq!(went, Ok(Went::UpToDate), "{said}");
        said
    }
}

fn changed(skin: &Path) -> Changed {
    match look(skin) {
        State::Changed(c) => *c,
        State::Fault(why) => panic!("{why}"),
        _ => panic!("nothing has changed"),
    }
}

#[test]
fn a_copy_knows_what_it_was_made_from() {
    let p = Place::new();
    let mine = p.copy("skins/dock");
    let says = p.get("skins/dock-mine/base/base.toml").unwrap();
    assert!(
        says.starts_with('#') && says.contains("name = \"dock\"\nfrom = \"Default\"\nreshell = "),
        "{says}"
    );
    assert_eq!(p.get("skins/dock-mine/base/skin.toml").as_deref(), Some(DOCK));
    assert!(p.at("skins/dock-mine/base/themes/mint/theme.toml").is_file());
    // Of pictures a mark is enough, and the picture for the list is nobody's concern.
    assert!(says.contains("\"cat.png\" = ") && !says.contains("preview"), "{says}");
    assert!(!p.at("skins/dock-mine/base/cat.png").exists());
    assert!(matches!(look(&mine), State::Same(r) if r.name == "dock"));
    assert_eq!(p.run("skins/dock-mine", What::Look).0, Ok(Went::UpToDate));
    // It is no skin, neither here nor when the skin around it has lost its file.
    assert_eq!(packs::files_in(&p.at("skins"), 50).len(), 2);
    std::fs::remove_file(&mine).unwrap();
    assert_eq!(packs::files_in(&p.at("skins"), 50).len(), 1);
}

/// So a copy of each can follow it: all their names and sizes fit, and everything that is in one is taken along.
#[test]
fn every_skin_that_comes_with_reshell_can_be_a_base() {
    let skins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
    let all: Vec<PathBuf> =
        packs::files_in(&skins, 100).into_iter().filter(|f| super::find::origin(f).is_some()).collect();
    assert!(all.len() > 20);
    for skin in all {
        let p = Place::new();
        let to = p.at("copy");
        take_along(&skin, &to).unwrap();
        let kept = super::record::Kept::read(&to).unwrap().unwrap();
        for (name, _) in save::parts(&skin).unwrap() {
            let known = kept.texts.contains_key(&name) || kept.record.pictures.contains_key(&name);
            assert!(known || name == "preview.png", "{name} of {}", skin.display());
        }
    }
}

#[test]
fn a_copy_of_a_copy_follows_the_same_base() {
    let p = Place::new();
    p.copy("skins/dock");
    p.change("skins/dock-mine/skin.toml", "width = 40", "width = 50");
    let second = p.copy("skins/dock-mine");
    assert_eq!(p.get("skins/dock-mine-mine/base/skin.toml").as_deref(), Some(DOCK));
    p.change("skins/dock/skin.toml", "'#102030'", "'#405060'");
    let c = changed(&second);
    plan(&second, &c).unwrap().update(&p.at("own")).unwrap();
    let got = p.get("skins/dock-mine-mine/skin.toml").unwrap();
    assert!(got.contains("width = 50") && got.contains("#405060"), "{got}");
    // One that somebody has made is no base.
    p.put("skins/other/skin.toml", DOCK);
    p.copy("skins/other");
    assert!(!p.at("skins/other-mine/base").exists());
}

#[test]
fn an_update_brings_what_the_base_has_changed_and_keeps_mine() {
    let p = Place::new();
    let mine = p.copy("skins/dock");
    p.change("skins/dock-mine/skin.toml", "width = 40", "width = 50 # mine");
    p.change("skins/dock-mine/x.luau", "my.n = 1", "my.n = 2");
    p.change("skins/dock/skin.toml", "text = 'x'", "text = 'y'\ntext_size = 12");
    p.change("skins/dock/x.luau", "function hit()", "function hit()\n  my.n = 3");
    p.put("skins/dock/cat.png", "two");
    p.put("skins/dock/new.luau", "local a = 1\n");
    p.change("skins/dock/themes/mint/theme.toml", "#102030", "#112233");
    let before = p.get("skins/dock-mine/skin.toml");
    let (went, said) = p.run("skins/dock-mine", What::Look);
    assert_eq!(went, Ok(Went::Waiting));
    for part in
        ["skin.toml, line 9, in [part.clock]", "+ text = 'y'", "new.luau is new", "cat.png is another one"]
    {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert_eq!(p.get("skins/dock-mine/skin.toml"), before, "looking changes nothing");

    let said = p.update();
    let got = p.get("skins/dock-mine/skin.toml").unwrap();
    assert!(got.contains("width = 50 # mine") && got.contains("text = 'y'\ntext_size = 12\ncolor"), "{got}");
    assert_eq!(p.get("skins/dock-mine/x.luau").unwrap(), "my.n = 2\n\nfunction hit()\n  my.n = 3\nend\n");
    assert_eq!(p.get("skins/dock-mine/cat.png").as_deref(), Some("two"));
    assert!(p.at("skins/dock-mine/new.luau").is_file() && p.at("skins/dock-mine/base/new.luau").is_file());
    assert!(p.get("skins/dock-mine/themes/mint/theme.toml").unwrap().contains("#112233"));
    assert!(!p.at("skins/dock-mine/base").join(CONFLICTS).exists());
    // What was there is kept, and the next one begins from here.
    assert!(said.contains("Your old files are in"));
    assert_eq!(p.get("own/replaced/dock-mine-base/skin.toml"), before);
    assert_eq!(p.get("own/replaced/dock-mine-base/base/skin.toml").as_deref(), Some(DOCK));
    assert!(matches!(look(&mine), State::Same(_)));
}

#[test]
fn where_both_have_changed_the_same_mine_stays_and_it_is_written_down() {
    let p = Place::new();
    p.copy("skins/dock");
    p.change("skins/dock-mine/skin.toml", "#102030", "#ffffff");
    p.put("skins/dock-mine/cat.png", "mine");
    p.change("skins/dock/skin.toml", "#102030", "#000000");
    p.put("skins/dock/cat.png", "theirs");
    let said = p.update();
    assert!(p.get("skins/dock-mine/skin.toml").unwrap().contains("#ffffff"));
    assert_eq!(p.get("skins/dock-mine/cat.png").as_deref(), Some("mine"));
    let notes = p.get(&format!("skins/dock-mine/base/{CONFLICTS}")).unwrap();
    for part in ["skin.toml, line 10, in [part.clock]", "color = '#102030'", "#000000", "#ffffff", "cat.png"]
    {
        assert!(notes.contains(part) && said.contains(part), "{part}: {notes}");
    }
    // The next one without any takes the notes away.
    p.change("skins/dock/skin.toml", "width = 40", "width = 44");
    p.update();
    assert!(!p.at("skins/dock-mine/base").join(CONFLICTS).exists());
}

#[test]
fn the_line_endings_of_a_drawing_do_not_count() {
    let p = Place::new();
    let svg = |r: u8, end: &str| format!("<svg width='9' height='9'>{end}<circle r='{r}'/>{end}</svg>{end}");
    p.put("skins/dock/dot.svg", &svg(1, "\n"));
    p.copy("skins/dock");
    // As git does on the way to another computer.
    p.put("skins/dock-mine/dot.svg", &svg(1, "\r\n"));
    p.put("skins/dock/dot.svg", &svg(2, "\n"));
    p.update();
    assert_eq!(p.get("skins/dock-mine/dot.svg"), Some(svg(2, "\n")));
    assert!(!p.at("skins/dock-mine/base").join(CONFLICTS).exists());
}

#[test]
fn a_file_goes_with_the_base_unless_the_skin_uses_it() {
    let p = Place::new();
    p.put("skins/dock/old.luau", "local a = 1\n");
    p.put("skins/dock/dog.png", "dog");
    p.copy("skins/dock");
    p.change(
        "skins/dock-mine/skin.toml",
        "text = 'x'\ncolor = '#102030'",
        "type = 'image'\nfile = 'dog.png'\nwidth = 9",
    );
    std::fs::remove_file(p.at("skins/dock/old.luau")).unwrap();
    std::fs::remove_file(p.at("skins/dock/dog.png")).unwrap();
    let said = p.update();
    assert!(!p.at("skins/dock-mine/old.luau").exists() && !p.at("skins/dock-mine/base/old.luau").exists());
    assert!(p.at("skins/dock-mine/dog.png").is_file());
    assert!(said.contains("old.luau goes") && said.contains("your skin uses it"), "{said}");
}

/// Each side alone is right, and both together are not.
#[test]
fn what_does_not_go_together_changes_nothing() {
    let p = Place::new();
    p.copy("skins/dock");
    p.change("skins/dock-mine/skin.toml", "content = ['clock']", "content = ['clock', 'more']");
    p.change(
        "skins/dock-mine/skin.toml",
        "[part.clock]",
        "[part.more]\ntext = 'more'\non.click = 'run hit'\n\n[part.clock]",
    );
    p.change("skins/dock/x.luau", "function hit()\nend\n", "");
    // The function that the maker runs is gone from the script.
    let all = || ["skin.toml", "x.luau", "base/base.toml"].map(|f| p.get(&format!("skins/dock-mine/{f}")));
    let before = all();
    let (went, said) = p.run("skins/dock-mine", What::Update);
    if let Err(why) = went {
        assert!(why.contains("nothing was changed") && why.contains("hit"), "{why}");
    } else {
        panic!("{said}");
    }
    assert_eq!(all(), before);
    assert!(!p.at("own").exists());
    // A skin with a mistake of its own is told so.
    p.put("skins/dock-mine/skin.toml", "nonsense");
    let why = p.run("skins/dock-mine", What::Look).0.unwrap_err();
    assert!(why.contains("has mistakes itself"), "{why}");
}

#[test]
fn a_base_that_is_gone_or_damaged_is_told_and_nothing_changes() {
    let p = Place::new();
    p.put("skins/neon/clock/skin.toml", DOCK);
    p.put("skins/neon/clock/x.luau", SCRIPT);
    p.put("skins/neon/pack.toml", "name = 'Neon'\nauthor = 'Ann'\n");
    let mine = p.copy("skins/neon/clock");
    assert!(mine.ends_with("skins/clock-mine/skin.toml"));
    assert!(matches!(look(&mine), State::Same(r) if r.from == "Neon"));
    // Its folder may have another name, because packs are found by what they say.
    std::fs::rename(p.at("skins/neon"), p.at("skins/neon-2")).unwrap();
    assert!(matches!(look(&mine), State::Same(_)));
    std::fs::rename(p.at("skins/neon-2/clock"), p.at("skins/neon-2/watch")).unwrap();
    let why = p.run("skins/clock-mine", What::Update).0.unwrap_err();
    assert!(why.contains("clock of the pack Neon, is not there"), "{why}");
    std::fs::rename(p.at("skins/neon-2/watch"), p.at("skins/neon-2/clock")).unwrap();
    // Git writes other line endings, and that is no damage.
    p.put("skins/clock-mine/base/skin.toml", &DOCK.replace('\n', "\r\n"));
    assert!(matches!(look(&mine), State::Same(_)));
    p.change("skins/clock-mine/base/skin.toml", "40", "41");
    let why = p.run("skins/clock-mine", What::Update).0.unwrap_err();
    assert!(why.contains("damaged: base/skin.toml has been changed"), "{why}");
    // To begin again puts it right, and what was there is kept.
    let (went, said) = p.run("skins/clock-mine", What::On(p.at("skins/neon-2/clock").display().to_string()));
    assert_eq!(went, Ok(Went::UpToDate));
    assert!(said.contains("cannot be told") && p.at("own/replaced/clock-mine-base/base/skin.toml").is_file());
    assert!(matches!(look(&mine), State::Same(_)));
}

/// It would stand for a skin that comes with Reshell.
#[test]
fn a_pack_that_calls_itself_default_is_no_base() {
    let p = Place::new();
    p.put("skins/a/dock/skin.toml", DOCK);
    p.put("skins/a/pack.toml", "name = 'default'\n");
    let mine = p.copy("skins/dock");
    std::fs::remove_dir_all(p.at("skins/dock")).unwrap();
    // The one of this project is found then, and never that of the pack.
    p.change("skins/a/dock/skin.toml", "width = 40", "width = 66");
    match look(&mine) {
        State::Changed(c) => assert!(!String::from_utf8_lossy(&c.now.texts["skin.toml"]).contains("66")),
        State::Fault(..) => {}
        _ => panic!(),
    }
    assert!(!save::copy(&p.at("skins/a/dock/skin.toml")).unwrap().parent().unwrap().join("base").exists());
}

#[test]
fn a_skin_made_by_hand_can_begin_to_follow() {
    let p = Place::new();
    p.put("skins/hand/skin.toml", &DOCK.replace("40", "60"));
    p.put("skins/hand/x.luau", SCRIPT);
    let dock = p.at("skins/dock").display().to_string();
    assert!(p.run("skins/hand", What::Look).0.unwrap_err().contains("follows no base"));
    assert_eq!(p.run("skins/hand", What::On(dock.clone())).0, Ok(Went::UpToDate));
    assert!(!p.at("own").exists(), "there was nothing to keep");
    p.change("skins/dock/skin.toml", "#102030", "#405060");
    assert_eq!(p.run("skins/hand", What::Update).0, Ok(Went::UpToDate));
    let got = p.get("skins/hand/skin.toml").unwrap();
    assert!(got.contains("width = 60") && got.contains("#405060"), "{got}");
    // Not itself, not one of the person's own, and none that comes with Reshell.
    let hand = p.at("skins/hand").display().to_string();
    assert!(p.run("skins/hand", What::On(hand.clone())).0.is_err());
    p.copy("skins/dock");
    assert!(p.run("skins/dock-mine", What::On(hand)).0.unwrap_err().contains("in a pack"));
    assert!(p.run("skins/dock", What::On(dock.clone())).0.unwrap_err().contains("comes with Reshell"));
    // A folder of that name with something else in it is not touched.
    p.put("skins/third/skin.toml", DOCK);
    p.put("skins/third/base/mine.txt", "mine");
    assert!(p.run("skins/third", What::On(dock)).0.unwrap_err().contains("something else"));
}

#[test]
fn a_whole_pack_is_looked_at_and_updated() {
    let p = Place::new();
    // Where a maker works on it is no folder called skins, so the base is found by its path once.
    for f in ["one", "two", "free"] {
        p.put(&format!("packs/mine/{f}/skin.toml"), DOCK);
        p.put(&format!("packs/mine/{f}/x.luau"), SCRIPT);
    }
    assert!(p.run("packs/mine", What::Look).0.unwrap_err().contains("No skin in this folder"));
    assert!(p.run("packs/mine", What::On("dock".into())).0.is_err());
    let dock = p.at("skins/dock").display().to_string();
    for f in ["one", "two"] {
        assert_eq!(p.run(&format!("packs/mine/{f}"), What::On(dock.clone())).0, Ok(Went::UpToDate));
    }
    // The dock of this project is what is found from there. It is another one, and does not go with a script of ours.
    let (went, said) = p.run("packs/mine", What::Look);
    assert!(went.is_ok() && said.contains("Follows no base."), "{said}");
    assert_eq!(said.matches("Follows dock, which comes with Reshell").count(), 2, "{said}");
}

#[test]
fn nothing_is_written_over_that_was_saved_in_between() {
    let p = Place::new();
    let mine = p.copy("skins/dock");
    p.change("skins/dock/skin.toml", "width = 40", "width = 44");
    let c = changed(&mine);
    let plan = plan(&mine, &c).unwrap();
    p.change("skins/dock-mine/skin.toml", "'x'\n", "'saved just now'\n");
    let why = plan.update(&p.at("own")).unwrap_err();
    assert!(why.contains("in the meantime"), "{why}");
    assert!(p.get("skins/dock-mine/skin.toml").unwrap().contains("width = 40"));
}

/// One file cannot be written, because a program holds it.
#[test]
fn an_update_that_fails_puts_everything_back() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Place::new();
    let mine = p.copy("skins/dock");
    p.change("skins/dock/skin.toml", "width = 40", "width = 44");
    p.change("skins/dock/x.luau", "my.n = 1", "my.n = 5");
    let c = changed(&mine);
    let plan = plan(&mine, &c).unwrap();
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&mine).unwrap();
    assert!(plan.update(&p.at("own")).unwrap_err().contains("as before"));
    drop(held);
    assert_eq!(p.get("skins/dock-mine/skin.toml").as_deref(), Some(DOCK));
    assert_eq!(p.get("skins/dock-mine/x.luau").as_deref(), Some(SCRIPT));
    assert!(matches!(look(&mine), State::Changed(_)));
}

/// What a skin may do is asked by what it wants, so an update can only tell what will be new.
#[test]
fn what_the_new_base_wants_is_told_before() {
    let p = Place::new();
    let mine = p.copy("skins/dock");
    p.change("skins/dock/skin.toml", "[panel.bar]", "[permissions]\nlaunch = true\n\n[panel.bar]");
    let plan = plan(&mine, &changed(&mine)).unwrap();
    assert_eq!(plan.wants.len(), 1, "{:?}", plan.wants);
    assert!(p.run("skins/dock-mine", What::Look).1.contains("will ask for the first time"));
}
