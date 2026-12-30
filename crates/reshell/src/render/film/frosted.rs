//! Films the ten skins of the pack Frosted Glass, each on its own, to judge how they move: how they open, what they do under the mouse
//! and how they close. The frames of each go into a folder with its name. Run it with `python docs/art/frosted.py`, which makes moving
//! pictures and strips of them.
use super::*;

/// Wide enough for the skin and the way it moves.
const SETS: [(&str, (f32, f32)); 10] = [
    ("dock", (820.0, 640.0)),
    ("start", (760.0, 740.0)),
    ("search", (760.0, 640.0)),
    ("controls", (800.0, 600.0)),
    ("tray", (420.0, 300.0)),
    ("island", (640.0, 260.0)),
    ("calendar", (560.0, 460.0)),
    ("weather", (440.0, 440.0)),
    ("notes", (440.0, 420.0)),
    ("explorer", (1080.0, 740.0)),
];

impl Studio {
    /// The key of what is called this, such as "app:1" in a list, or "button". The first of those that are there.
    fn key(&self, name: &str) -> String {
        let (mut found, mut all) = (None, vec![]);
        for (_, s) in self.cast[0].sheets.values() {
            s.body.walk(&mut |n| {
                let last = n.key.rsplit('/').next().unwrap_or_default();
                all.push(last.to_string());
                if found.is_none() && (last == name || last.split(':').next() == Some(name)) {
                    found = Some(n.key.clone());
                }
            });
        }
        found.unwrap_or_else(|| panic!("There is no {name}, only {all:?}"))
    }
    /// Go there in so many seconds, and stay a little.
    fn to(&mut self, name: &str, seconds: f32) {
        for part in [seconds, 0.1] {
            // What grows under the mouse is somewhere else by then.
            let at = self.middle(&self.key(name));
            self.roll(part, Some(at));
        }
        self.roll(0.45, None);
    }
    fn tap(&mut self, name: &str) {
        self.to(name, 0.5);
        self.click();
    }
    /// The function of the script of this panel, as an `on.change` or `on.hover` calls it.
    fn script(&mut self, panel: &str, f: &str) {
        let at = self.cast[0].skin.panels.iter().position(|p| p.name == panel).unwrap();
        let who = itself(&self.cast[0].skin, at);
        self.call(0, at, |m, given, now| {
            let done = m.call(f, &Record::new(), None, given, now, who.clone());
            Some(done.map(|out| (who.clone(), out)))
        });
    }
    /// The sources with one of them changed.
    fn hear(&mut self, feed: &str, change: impl FnOnce(&mut Answer)) {
        let mut answer = (*self.cast[0].session.fed[feed]).clone();
        // It remembers what was made of the old list.
        answer.memo = Default::default();
        change(&mut answer);
        self.cast[0].session.hear(feed, &Rc::new(answer));
    }
    fn say(&mut self, name: &str, to: Val) {
        self.cast[0].session.my.insert(name.into(), to);
    }
}

fn act(s: &mut Studio, skin: &str) {
    let far = (s.screen.0 - 30.0, 30.0);
    match skin {
        "dock" => {
            let apps = ["Letter to Ada", "Holiday pictures", "Music", "Weather", "Paint", "Maps", "Recipes"];
            s.sample.apps = apps.iter().zip(1..).map(|(t, id)| window(id, t)).collect();
            s.windows = s.sample.apps.clone();
            s.roll(0.4, None);
            s.to("app:p104", 0.5);
            let end = s.middle(&s.key("stack"));
            s.roll(1.6, Some(end));
            s.tap("app:5");
            s.roll(0.6, None);
            s.windows.push(window(8, "Calendar"));
            s.sample.apps.push(window(8, "Calendar"));
            s.roll(0.8, None);
            s.tap("stack");
            s.roll(1.2, None);
            s.to("file", 0.5);
        }
        "start" => {
            s.roll(0.3, None);
            s.tap("button");
            s.roll(1.4, None);
            s.to("tile", 0.5);
            s.tap("to_all");
            s.roll(0.9, None);
            s.tap("back");
            s.roll(0.8, None);
            s.tap("leave");
            s.roll(0.9, None);
        }
        "search" => {
            s.roll(0.3, None);
            s.tap("open");
            s.roll(0.8, None);
            for (typed, answer) in [("m", ""), ("ma", ""), ("m", ""), ("", ""), ("12*4", "48")] {
                s.say("search", Val::Text(typed.into()));
                s.say("answer", Val::Text(answer.into()));
                s.roll(0.45, None);
            }
            s.say("search", Val::Text(String::new()));
            s.say("answer", Val::Text(String::new()));
            s.roll(0.5, None);
            for i in 1..4 {
                let list = s.key("found");
                s.cast[0].session.picks.insert(list, i);
                s.roll(0.35, None);
            }
        }
        "controls" => {
            s.roll(0.3, None);
            s.tap("button");
            s.roll(1.2, None);
            s.to("volume", 0.6);
            s.to("sound_head", 0.4);
            s.to("wifi", 0.5);
            s.sample.data.controls.wifi = Some(false);
            s.roll(0.6, None);
            s.sample.data.controls.wifi = Some(true);
            s.roll(0.6, None);
            s.to("page_colors", 0.5);
        }
        "tray" => {
            let all = ["Cloud", "Player", "Updates", "Mail", "Sound", "Backup", "Chat", "Keys", "Graphics"];
            let icon = |(id, n): (u64, &&str)| TrayIcon {
                id,
                name: n.to_string(),
                tip: n.to_string(),
                icon: Some(0),
            };
            s.sample.tray = (200..).zip(&all).map(icon).collect();
            s.roll(0.3, None);
            s.tap("button");
            s.roll(1.4, None);
            s.to("slot:201", 0.5);
            s.to("slot:203", 0.4);
            s.to("slot:207", 0.4);
        }
        "island" => {
            s.hear("song", |a| _ = a.values.insert("playing".into(), Val::Flag(false)));
            s.hear("song", |a| _ = a.values.insert("title".into(), Val::Nothing));
            for n in ["news", "asks"] {
                s.hear(n, |a| _ = a.values.insert("count".into(), Val::Num(0.0)));
            }
            s.roll(0.4, None);
            let at = s.middle("island@1");
            s.roll(0.5, Some(at));
            s.roll(1.1, None);
            s.roll(0.4, Some(far));
            s.roll(0.8, None);
            s.hear("song", |a| {
                a.values.insert("playing".into(), Val::Flag(true));
                a.values.insert("title".into(), Val::Text("Morning by the Lake".into()));
            });
            s.roll(1.1, None);
            s.roll(0.4, Some(at));
            s.roll(1.2, None);
            s.roll(0.4, Some(far));
            s.roll(0.8, None);
            for v in [68, 78, 88] {
                s.sample.data.controls.volume = Some(v);
                s.script("island", "loud");
                s.roll(0.35, None);
            }
            s.roll(2.2, None);
            s.hear("news", |a| {
                a.values.insert("count".into(), Val::Num(4.0));
                a.values.insert("fresh".into(), Val::Flag(true));
            });
            s.roll(1.4, None);
        }
        "calendar" => {
            s.roll(0.8, None);
            s.to("one", 0.5);
            for part in ["next", "next", "back"] {
                s.tap(part);
                s.roll(0.8, None);
            }
        }
        "weather" => {
            s.roll(1.4, None);
            s.to("now", 0.7);
            s.roll(0.8, None);
            let (x, _) = s.middle(&s.key("day"));
            s.to("day", 0.6);
            s.roll(0.4, None);
            s.roll(1.4, Some((x, 330.0)));
            s.roll(0.8, None);
        }
        "notes" => {
            s.roll(0.8, None);
            s.hear("notes", |a| {
                let mut new = a.list[0].clone();
                new.insert("id".into(), Val::Text("99".into()));
                new.insert("title".into(), Val::Text("Bring the blue lantern".into()));
                a.list.insert(0, new);
            });
            s.roll(1.1, None);
            s.to("note:99", 0.6);
            s.to("note:8", 0.5);
            s.click();
            s.roll(1.0, None);
            let top = s.middle(&s.key("title"));
            s.roll(0.5, Some((top.0 + 120.0, top.1)));
            s.grab();
            s.roll(0.7, Some((top.0 + 190.0, top.1 + 60.0)));
            s.roll(0.5, None);
            s.roll(0.7, Some((top.0 + 120.0, top.1)));
            s.held = None;
            s.cast[0].session.dragged = None;
            s.down = false;
            s.roll(0.8, None);
        }
        "explorer" => {
            s.roll(0.4, None);
            s.to("tile", 0.5);
            // Into the folder: other files.
            s.hear("files", |a| {
                a.list.truncate(7);
                for (i, r) in a.list.iter_mut().enumerate() {
                    r.insert("id".into(), Val::Text(format!("{}", 900 + i)));
                }
                a.files.truncate(7);
                a.files.iter_mut().zip(900..).for_each(|(f, id)| f.id = id);
            });
            s.roll(1.0, None);
            s.tap("look");
            s.roll(0.9, None);
        }
        other => panic!("{other} has no part to play"),
    }
    // Away with the mouse, and it closes.
    s.roll(0.6, Some(far));
    s.click();
    s.roll(0.9, None);
}

#[test]
#[ignore = "paints how the pack Frosted Glass moves: python docs/art/frosted.py"]
fn the_film_of_frosted_glass() {
    let _queue = crate::ready().unwrap();
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let all = env("RESHELL_FILM").expect("RESHELL_FILM is a folder for the frames");
    let wall = env("RESHELL_WALL").expect("RESHELL_WALL is the picture behind the glass");
    let only = std::env::var("RESHELL_SKINS").unwrap_or_default();
    for (skin, screen) in SETS.iter().filter(|s| only.is_empty() || only.split(',').any(|o| o == s.0)) {
        let to = all.join(skin);
        std::fs::create_dir_all(&to).unwrap();
        let wall = crate::paint::picture_in(&std::fs::read(&wall).unwrap(), 4096).expect("a picture");
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/frosted-glass");
        let mut s = Studio::new(to.clone(), &[pack.join(skin).join("skin.toml")], *screen, Some(wall));
        s.mouse = (screen.0 - 30.0, 30.0);
        let Actor { skin: made, session, .. } = &mut s.cast[0];
        for p in made.panels.iter().filter(|p| p.base.place == Some(Place::Free)) {
            let at = if p.window { (50.0, 50.0) } else { (50.0, 40.0) };
            session.spots.insert(p.name.clone(), at);
        }
        act(&mut s, skin);
        std::fs::write(to.join("mouse.txt"), &s.way).unwrap();
        println!("{skin}: {} frames", s.frame);
    }
}
