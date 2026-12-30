//! What the skin editor and the desktop have to do with each other: the thing that is worked on can be seen there, and can
//! be chosen there.
//!
//! - "Point at it": the next click on a panel chooses the part under the mouse and does nothing else. Until then the
//!   part that would be chosen has an outline. A click on another skin takes that one into the editor.
//! - A panel that is closed opens while something in it is worked on, and closes afterwards. One that the person has
//!   opened stays open.
//! - What counts for the whole skin, such as its colours, is seen on one of its panels: see `preview`.
use super::MAIN;
use crate::app::{App, SWING};
use crate::events::Mouse;
use reshell_skin::{Action, Place, Record, Skin, Switch, Who, write};
use std::time::Instant;

/// How long the outline stays on a thing that was chosen in the list.
const MARK_MS: u32 = 700;
/// Hardly any skin has it, so it is seen on all of them.
const MARK: &str = "\"#ff4fa3\"";

/// The skin with an outline around this thing, or in another colour when it can have none. The first of them that the
/// reader accepts is shown.
fn marked(text: &str, thing: &[String]) -> Vec<String> {
    let with = |key: &str, text: &str, value: &str| {
        write::set(text, &[thing, &[key.to_string()]].concat(), value).unwrap_or_default()
    };
    if thing.len() != 2 || thing[0] != "panel" && thing[0] != "part" {
        return vec![];
    }
    let outline = with("border_width", &with("border", text, MARK), "2");
    let all = [outline, with("color", text, MARK), with("background", text, MARK)];
    all.into_iter().filter(|t| !t.is_empty()).collect()
}

/// The panel on which one sees best what counts for the whole skin: the one that was worked on last, or else the first
/// that is no bar. A bar is on the screen anyway, so it is only taken when there is nothing else. Menus at the mouse and
/// what is about an entry of a list would be empty.
fn preview(skin: &Skin, last: Option<&str>) -> Option<usize> {
    let bar = |p: usize| skin.edge(p).is_some();
    if let Some(p) = last.and_then(|n| skin.panel(n)).filter(|p| !bar(*p)) {
        return Some(p);
    }
    let shows = |p: &usize| {
        let its = &skin.panels[*p];
        !its.about && !its.peek && !matches!(its.base.place, Some(Place::Mouse))
    };
    // One that is always there is what the skin is about, and the others only belong to it.
    (0..skin.panels.len()).filter(shows).min_by_key(|p| (bar(*p), !skin.panels[*p].open))
}

impl App {
    /// The mouse chooses a part now, on the panel at hand.
    pub fn points(&self) -> bool {
        !self.desk.own && self.editor.as_ref().is_some_and(|e| e.pointing)
    }

    /// Begin to point, or stop. False: nothing was to stop. This may come from the desk of the control panel, so
    /// `follow_pointing` takes the outline away.
    pub fn point(&mut self, on: bool) -> bool {
        let Some(e) = &mut self.editor else { return false };
        self.news_for_panel = true;
        std::mem::replace(&mut e.pointing, on)
    }

    /// The mouse on a panel while somebody points. Whatever this would do otherwise does not happen.
    pub fn point_with_mouse(&mut self, window: isize, what: Mouse, x: i32, y: i32) {
        let Some(v) = self.desk.views.iter().find(|v| v.is_input(window)) else { return };
        let skin = self.desk.live.skin();
        let under = v.hit(x, y, Instant::now()).map(|n| match n.part {
            Some(p) => vec!["part".to_string(), skin.parts[p].name.clone()],
            None => vec!["panel".to_string(), skin.panels[v.panel].name.clone()],
        });
        let under = under.map(|path| (self.desk.file.clone(), path));
        let Some(e) = &mut self.editor else { return };
        match what {
            Mouse::Down => {
                (e.pointed, e.pointing, e.under) = (under, false, None);
                self.news_for_panel = true;
            }
            Mouse::Move | Mouse::Leave => {
                let under = under.filter(|_| what == Mouse::Move);
                if e.under == under {
                    return;
                }
                e.under = under.clone();
                self.news_for_panel = true;
                // Only the skin in the editor can be shown another way.
                if !self.away {
                    match under {
                        Some((_, path)) => self.mark(&path, None),
                        None => self.end_swing(),
                    }
                }
            }
            _ => {}
        }
    }

    /// Something was pointed at. It is chosen in the editor, which may have to turn to its skin first.
    pub fn follow_pointing(&mut self) {
        let Some(e) = &mut self.editor else { return };
        let pointed = e.pointed.take();
        if pointed.is_some() || !e.pointing && e.under.take().is_some() {
            self.end_swing();
        }
        let Some((file, thing)) = pointed else { return };
        if file != self.desk.file {
            let topic = self.editor.as_ref().map(|e| e.topic);
            self.choose_skin(&file);
            self.start_editor();
            if let (Some(e), Some(topic)) = (&mut self.editor, topic)
                && e.topic != topic
            {
                e.turn(topic);
            }
        }
        let Some(e) = &mut self.editor else { return };
        if e.things.iter().any(|t| t.path == thing) {
            e.pick(thing);
            e.folded = false;
            self.thing_picked();
        }
        self.open_panel().unwrap_or_default();
    }

    /// Another thing is shown in the editor: its panel is open, and one sees which thing it is.
    pub fn thing_picked(&mut self) {
        self.hold_panel_open();
        if let Some(thing) = self.editor.as_ref().map(|e| e.thing.clone()) {
            self.mark(&thing, Some(MARK_MS));
        }
        // Another list begins at its top.
        if let Some(p) = &mut self.panel {
            p.session.scrolls.retain(|k, _| !k.ends_with("/knobs"));
        }
    }

    /// Show an outline around it, for a moment or until it is taken away.
    fn mark(&mut self, thing: &[String], ms: Option<u32>) {
        let Some(e) = &self.editor else { return };
        let all = marked(&e.text, thing);
        self.end_swing();
        if let Some(new) = all.into_iter().find(|t| self.show_text(t).is_ok()) {
            self.editor.iter_mut().for_each(|e| e.swung = Some(new.clone()));
            ms.into_iter().for_each(|ms| self.timer(SWING, ms));
        }
    }

    /// Open the panel of the chosen thing if it is closed, and close the last one that was only open for this.
    fn hold_panel_open(&mut self) {
        let want = self.its_panel();
        let open = want.is_some_and(|p| self.desk.session.is_open(self.desk.live.skin(), p));
        let name = want.map(|p| self.desk.live.skin().panels[p].name.clone());
        if self.editor.as_ref().is_some_and(|e| e.opened.is_some() && e.opened != name) {
            self.close_held();
        }
        if name.is_some() {
            self.editor.iter_mut().for_each(|e| e.last = name.clone());
        }
        if let (Some(p), false) = (want, open) {
            self.switch_panel(p, Switch::On);
            self.editor.iter_mut().for_each(|e| e.opened = name.clone());
        }
    }

    /// Nobody works on it any more.
    pub fn close_held(&mut self) {
        let Some(name) = self.editor.as_mut().and_then(|e| e.opened.take()) else { return };
        if let Some(p) = self.desk.live.skin().panel(&name) {
            self.switch_panel(p, Switch::Off);
        }
    }

    /// The panel that is chosen, or one with the chosen part in it. For the whole skin its preview.
    pub fn its_panel(&self) -> Option<usize> {
        let e = self.editor.as_ref()?;
        match &e.thing[..] {
            [_] => preview(self.desk.live.skin(), e.last.as_deref()),
            thing => self.panel_of(thing),
        }
    }
    pub fn panel_of(&self, thing: &[String]) -> Option<usize> {
        let [group, name, ..] = thing else { return None };
        let skin = self.desk.live.skin();
        if group == "panel" {
            return skin.panel(name);
        }
        // One that can be seen already is better than another one.
        let all = skin.panels_with(name);
        all.iter().find(|p| self.desk.session.is_open(skin, **p)).or(all.first()).copied()
    }

    pub fn switch_panel(&mut self, panel: usize, to: Switch) {
        let home = self.screens.iter().find(|s| s.primary).or(self.screens.first()).map(|s| s.id);
        let Some(screen) = home else { return };
        let key = format!("{}@{screen}", self.desk.live.skin().panels[panel].name);
        let who = Who { panel, screen, key, app: None, event: Record::new() };
        self.run(&[Action::Panel(to, panel)], &who);
    }

    /// The entry of a list in the control panel that was clicked.
    pub fn entry(&self, who: &Who) -> Option<Record> {
        let p = self.panel.as_ref()?;
        debug_assert_eq!(who.panel, MAIN);
        p.session.entry(p.live.skin(), &who.key).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "[colors]\nink = '#fff'\n[panel.a]\nborder = ['ink', '#000']\ncontent = ['b', 'c']\n\
                        [part.b]\ntext = 'x'\n[part.c]\ntype = 'icon'\nsymbol = 'E700'\n";

    #[test]
    fn everything_that_can_be_seen_can_be_marked() {
        for thing in [["panel", "a"], ["part", "b"], ["part", "c"]] {
            let all = marked(FILE, &thing.map(String::from));
            let good = all.iter().find(|t| reshell_skin::parse(t).is_ok());
            assert!(good.is_some_and(|t| t.contains("#ff4fa3")), "{thing:?}: {all:?}");
        }
        assert!(marked(FILE, &["colors".into()]).is_empty());
        assert!(marked(FILE, &[]).is_empty());
    }

    #[test]
    fn the_whole_skin_is_seen_on_its_best_panel() {
        let skins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
        let of = |name: &str, last: Option<&str>| {
            let text = std::fs::read_to_string(skins.join(name).join("skin.toml")).unwrap();
            let skin = reshell_skin::parse(&text).unwrap();
            preview(&skin, last).map(|p| skin.panels[p].name.clone())
        };
        for (skin, panel) in [
            ("start", "start"),
            ("launcher", "launcher"),
            ("controls", "controls"),
            ("bubble", "today"),
            // Its window is there already, and its menus are not what it is about.
            ("explorer", "window"),
            ("files", "files"),
            // There is nothing but a bar.
            ("starter", "bar"),
            ("dock", "dock"),
        ] {
            assert_eq!(of(skin, None).as_deref(), Some(panel), "{skin}");
        }
        // What was worked on last stays, unless that was a bar or is gone.
        assert_eq!(of("explorer", Some("views")).as_deref(), Some("views"));
        assert_eq!(of("start", Some("bar")).as_deref(), Some("start"));
        assert_eq!(of("start", Some("gone")).as_deref(), Some("start"));
        assert_eq!(preview(&Skin::default(), None), None);
    }
}
