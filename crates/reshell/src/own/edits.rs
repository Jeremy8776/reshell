//! The skin editor at work: each change is read as a skin, shown on the screen, and saved a moment later.
//!
//! - A change that the reader refuses does nothing at all. So the file never gets a mistake from here.
//! - The file is written whole or not at all, and never over what another program has saved: see `save.rs`.
//! - When another program saves the skin, its version counts, and the steps back are forgotten.
use super::editor::{Editor, id_of};
use super::{MAIN, save};
use crate::app::{App, EDITED, SWING};
use crate::events::{Event, post};
use crate::hand::Hold;
use crate::{menu, watch};
use reshell_skin::knobs::Means;
use reshell_skin::{Action, Files, Record, Switch, Val, Who, movers, swing, write};
use windows::core::Result;

/// Saved when nothing has changed for this long.
const PAUSE_MS: u32 = 400;
/// And tried again after this long.
const AGAIN_MS: u32 = 3000;
/// How long things stay up that show a movement.
const HOP_MS: u32 = 260;

type Done = std::result::Result<(), String>;

/// What the editor answers to. The other orders are in `mod.rs`.
pub const ORDERS: [&str; 14] = [
    "look", "back", "thing", "slide", "choose", "word", "name", "mix", "unset", "undo", "redo", "try",
    "show", "copy",
];

impl App {
    /// Do what was clicked in the editor. False: that is no order of the editor.
    pub fn obey_edit(&mut self, order: &str, who: &Who) -> bool {
        let done = match order {
            "look" => {
                self.start_editor();
                Ok(())
            }
            "copy" => return self.copy_skin(),
            _ if !ORDERS.contains(&order) => return false,
            _ if self.editor.is_none() => Ok(()),
            _ => self.edit_order(order, who),
        };
        if let (Err(e), Some(editor)) = (done, &mut self.editor) {
            editor.note = Some(e);
        }
        self.show_editor();
        true
    }

    fn start_editor(&mut self) {
        // Of a skin with a mistake the page shows the mistake.
        if self.desk.live.problems().is_some() || !self.desk.ever {
            return;
        }
        // To change its look, one has to see it.
        if let Err(e) = self.switch_skin(&self.desk.file.clone(), true) {
            return menu::tell(self.control.0, &e);
        }
        let area = self.screens.iter().find(|s| s.primary).or(self.screens.first()).map(|s| s.area());
        match save::read(&self.desk.file) {
            Ok(b) => self.editor = Editor::new(b, area.unwrap_or((1920.0, 1080.0))),
            Err(e) => menu::tell(self.control.0, &format!("The skin file cannot be read: {e}")),
        }
        // It may be newer than what is shown, or worse. Then the file decides.
        if let Some(text) = self.editor.as_ref().map(|e| e.text.clone())
            && self.show_text(&text).is_err()
        {
            self.editor = None;
            self.news_for_panel = true;
        }
        // What is changed is seen as it is in the file.
        self.lay_theme();
    }

    /// Back to the page about the skin. What is not saved yet is saved now.
    pub fn end_editor(&mut self) {
        if self.editor.is_none() {
            return;
        }
        self.end_swing();
        self.save_edits(true);
        self.editor = None;
        self.lay_theme();
    }

    fn edit_order(&mut self, order: &str, who: &Who) -> Done {
        let entry = self.entry(who).unwrap_or_default();
        let id = entry.get("id").map(Val::show).unwrap_or_default();
        let Some(e) = &mut self.editor else { return Ok(()) };
        let knob = e.knob(&id).cloned();
        let chosen = e.chosen.clone().and_then(|c| e.knob(&id_of(&c)).cloned());
        match (order, knob, chosen) {
            ("back", ..) => self.end_editor(),
            ("thing", ..) => {
                if let Some(t) = e.things.iter().find(|t| id_of(&t.path) == id) {
                    e.pick(t.path.clone());
                    // Another list begins at its top.
                    if let Some(p) = &mut self.panel {
                        p.session.scrolls.retain(|k, _| !k.ends_with("/knobs"));
                    }
                }
            }
            ("slide", Some(k), _) => {
                let at = entry.get("at").and_then(Val::number).unwrap_or(0.0) as f32;
                let pulled = self.panel.as_ref().is_some_and(|p| matches!(p.hold, Hold::Slider(_)));
                if let Some(v) = e.slid(&k, at, !pulled) {
                    return self.change(&k.path, &v, true);
                }
            }
            ("choose", Some(k), _) => {
                e.choose(k.path);
                let line = who.key.find("/knob:").map(|i| i + 1);
                let end = line.map(|l| who.key[l..].find('/').map_or(who.key.len(), |n| l + n));
                e.reveal = end.map(|n| who.key[..n].to_string());
            }
            ("word" | "name", _, Some(k)) => return self.change(&k.path, &k.literal(&id), false),
            ("mix", _, Some(k)) if k.means == Means::Color => {
                let my = self.panel.as_ref().map(|p| &p.session.my);
                let at = |n: &str| my.and_then(|m| m.get(n)?.number()).unwrap_or(0.0) as f32;
                let made = e.mix([at("hue"), at("strength"), at("light"), at("solid")]);
                return self.change(&k.path, &k.literal(&made), true);
            }
            ("unset", Some(k), _) => {
                let new = write::remove(&e.text, &k.path)?;
                return self.show_change(&k.path, new, false);
            }
            ("undo" | "redo", ..) => {
                let back = order == "undo";
                if let Some(text) = e.step(back) {
                    self.show_text(&text)?;
                    self.editor.iter_mut().for_each(|e| e.stepped(back));
                    self.timer(EDITED, PAUSE_MS);
                }
            }
            ("try", ..) => {
                let path: Vec<String> = id.split('|').map(String::from).collect();
                self.try_spring(&path);
            }
            ("show", ..) => {
                if let Some(p) = self.its_panel() {
                    self.switch_panel(p, Switch::Flip);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Give a setting another value. `pull`: this goes on, and all of it is one step back.
    fn change(&mut self, path: &[String], literal: &str, pull: bool) -> Done {
        let Some(e) = &self.editor else { return Ok(()) };
        let new = e.with(path, literal)?;
        self.show_change(path, new, pull)
    }

    fn show_change(&mut self, path: &[String], new: String, pull: bool) -> Done {
        if self.editor.as_ref().is_none_or(|e| e.text == new) {
            return Ok(());
        }
        self.show_text(&new)?;
        // Where a panel was dragged to counts for more than its settings, so that would hide the change.
        if let [group, panel, .., last] = path
            && group == "panel"
            && matches!(&last[..], "x" | "y" | "place")
        {
            self.put_back(Some(panel));
        }
        self.stop(SWING);
        self.editor.iter_mut().for_each(|e| {
            e.accept(new.clone(), pull.then_some(path));
            e.moved = Some(path.to_vec());
        });
        self.timer(EDITED, PAUSE_MS);
        Ok(())
    }

    /// Put this text on the screen, in place of the file. When it is no good, nothing happens.
    fn show_text(&mut self, text: &str) -> Done {
        let Some(e) = &self.editor else { return Ok(()) };
        let done = self.desk.live.offer_text(e.marked_bytes(text), &reshell_script::check);
        done.map_err(|p| p.0.first().map(|p| p.message.clone()).unwrap_or_default())?;
        // Only the look is different: scripts, states and what is open go on.
        self.desk.changed = true;
        self.desk.look_up_needs();
        Ok(())
    }

    /// Nothing has changed for a moment.
    pub fn edits_rest(&mut self) {
        self.save_edits(false);
        if self.panel.as_ref().is_some_and(|p| matches!(p.hold, Hold::Slider(_))) {
            // The button is still down, so this is one step and goes on.
            return self.timer(EDITED, PAUSE_MS);
        }
        self.editor.iter_mut().for_each(Editor::rest);
        let moved = self.editor.as_mut().and_then(|e| e.moved.take());
        if let Some(path) = moved.filter(|p| p[0] == "springs" || p.iter().any(|n| n == "move")) {
            self.swing(&path);
        }
        self.show_editor();
    }

    /// Save what has changed. `last`: there is no later, so the person has to know when it fails.
    pub fn save_edits(&mut self, last: bool) {
        self.stop(EDITED);
        let Some(e) = &mut self.editor else { return };
        if !e.dirty() {
            return;
        }
        let new = e.bytes();
        let problem = match save::write(&self.desk.file, &e.disk, &new) {
            Ok(()) => {
                e.disk = new;
                return;
            }
            Err(save::Fault::Changed) => {
                // The file counts. It is read again, also when Windows has nothing more to say about it.
                let file = self.desk.file.clone();
                post(Event::File { read: watch::folder(&file), file });
                "Another program has changed the skin file, so your last change was not saved".to_string()
            }
            Err(save::Fault::Failed(why)) => {
                if !last {
                    self.timer(EDITED, AGAIN_MS);
                }
                why
            }
        };
        self.editor.iter_mut().for_each(|e| e.note = Some(problem.clone()));
        if last {
            menu::tell(self.control.0, &problem);
        }
    }

    /// The folder of the skin was read. As long as the file is what we know, our text counts.
    pub fn with_edits(&mut self, read: Files) -> Files {
        let Some(e) = &mut self.editor else { return read };
        // It may have been read before we saved again.
        let known = |b: &[u8]| b == e.disk;
        let now = if matches!(&read.skin, Ok(b) if known(b)) {
            Ok(e.disk.clone())
        } else {
            save::read(&self.desk.file)
        };
        match now {
            Ok(b) if known(&b) => {
                let text = e.swung.as_ref().unwrap_or(&e.text);
                Files { skin: Ok(e.marked_bytes(text)), ..read }
            }
            Ok(b) => {
                let (thing, note) = (
                    e.thing.clone(),
                    e.dirty().then_some(
                        "Another program has changed the skin file, so your last change was not saved"
                            .to_string(),
                    ),
                );
                self.editor = Editor::new(b.clone(), e.area).map(|mut e| {
                    if e.things.iter().any(|t| t.path == thing) {
                        e.pick(thing);
                    }
                    e.note = note;
                    e
                });
                self.show_editor();
                Files { skin: Ok(b), ..read }
            }
            Err(_) => read,
        }
    }

    /// After the folder was read: a skin with a mistake has nothing to edit.
    pub fn check_editor(&mut self) {
        if self.desk.live.problems().is_some() && self.editor.is_some() {
            self.end_editor();
        }
        // It also ends when the file is no text any more. Then the theme belongs over the skin again.
        self.lay_theme();
    }

    /// Let everything hop that moves by this spring.
    fn swing(&mut self, path: &[String]) {
        let Some(new) = self.editor.as_ref().and_then(|e| swing(&e.text, path)) else { return };
        if self.show_text(&new).is_ok() {
            self.editor.iter_mut().for_each(|e| e.swung = Some(new.clone()));
            self.timer(SWING, HOP_MS);
        }
    }
    pub fn end_swing(&mut self) {
        self.stop(SWING);
        if let Some(e) = &mut self.editor
            && e.swung.take().is_some()
        {
            let text = e.text.clone();
            let _ = self.show_text(&text);
        }
    }

    /// The same on request. When only closed panels move by it, one of them opens, which shows it better.
    fn try_spring(&mut self, path: &[String]) {
        let Some(e) = &self.editor else { return };
        let panels: Vec<usize> =
            movers(&e.text, path).iter().filter_map(|thing| self.panel_of(thing)).collect();
        let skin = self.desk.live.skin();
        match panels.first() {
            Some(first) if !panels.iter().any(|p| self.desk.session.is_open(skin, *p)) => {
                self.switch_panel(*first, Switch::On);
            }
            _ => self.swing(path),
        }
    }

    /// The panel that is chosen, or the first with the chosen part in it.
    fn its_panel(&self) -> Option<usize> {
        self.panel_of(&self.editor.as_ref()?.thing)
    }
    fn panel_of(&self, thing: &[String]) -> Option<usize> {
        let [group, name, ..] = thing else { return None };
        let skin = self.desk.live.skin();
        if group == "panel" { skin.panel(name) } else { skin.panel_with(name) }
    }

    fn switch_panel(&mut self, panel: usize, to: Switch) {
        let home = self.screens.iter().find(|s| s.primary).or(self.screens.first()).map(|s| s.id);
        let Some(screen) = home else { return };
        let key = format!("{}@{screen}", self.desk.live.skin().panels[panel].name);
        let who = Who { panel, screen, key, app: None, event: Record::new() };
        self.run(&[Action::Panel(to, panel)], &who);
    }

    fn copy_skin(&mut self) -> bool {
        self.save_edits(true);
        let done = save::copy(&self.desk.file).and_then(|f| self.put_in_place(f));
        if let Err(e) = done {
            menu::tell(self.control.0, &e);
        }
        self.news_for_panel = true;
        true
    }

    /// Bring the page up to date.
    pub fn show_editor(&mut self) {
        let Some(p) = &mut self.panel else { return };
        let editing = self.editor.is_some();
        if p.session.my.insert("editing".into(), Val::Flag(editing)) != Some(Val::Flag(editing)) {
            // What the keyboard was at is not there any more.
            (p.session.at, p.session.focus) = (None, None);
        }
        p.changed = true;
        let Some(e) = &mut self.editor else { return };
        let mut new = e.values(self.desk.live.skin());
        // What is being typed stays as it is.
        let focus = p.session.focus.as_ref();
        if let Some(typed) = focus.and_then(|f| p.session.entry(p.live.skin(), &f.key))
            && let Some(Val::List(rows)) = new.get_mut("knobs")
            && let Some(row) = rows.iter_mut().find(|r| r.get("id") == typed.get("id"))
            && let Some(shown) = typed.get("shown")
        {
            row.insert("shown".into(), shown.clone());
        }
        p.session.my.extend(new);
        self.show_open();
    }

    /// Whether the panel that is worked on can be seen.
    fn show_open(&mut self) {
        let skin = self.desk.live.skin();
        let panel = self.its_panel();
        let open = panel.is_some_and(|p| self.desk.session.is_open(skin, p));
        let Some(p) = &mut self.panel else { return };
        for (name, is) in [("panel", panel.is_some()), ("open", open)] {
            p.changed |= p.session.my.insert(name.into(), Val::Flag(is)) != Some(Val::Flag(is));
        }
    }

    /// Before the control panel is drawn: a text that was typed counts as soon as its field is left.
    pub fn follow_editor(&mut self) {
        let (Some(e), Some(p)) = (&self.editor, &self.panel) else { return };
        let focus = p.session.focus.as_ref().and_then(|f| p.session.entry(p.live.skin(), &f.key));
        let busy = focus.and_then(|r| r.get("id"));
        let typed = p.session.list("knobs").iter().find_map(|r| {
            let (id, is) = (r.get("id")?, r.get("shown")?.show());
            let k = e.knob(&id.show()).filter(|k| k.shown != is && Some(id) != busy)?;
            Some((k.clone(), is))
        });
        if let Some((k, is)) = typed {
            let done = if is.trim().is_empty() && k.optional() {
                write::remove(&e.text, &k.path).and_then(|new| self.show_change(&k.path, new, false))
            } else {
                self.change(&k.path, &k.literal(&is), false)
            };
            if let (Err(why), Some(e)) = (done, &mut self.editor) {
                e.note = Some(why);
            }
            self.show_editor();
        }
        self.show_open();
    }

    /// After the control panel was drawn: an open choice takes room from the list, which must not hide the line
    /// it belongs to.
    pub fn reveal_choice(&mut self) -> Result<()> {
        let Some(key) = self.editor.as_mut().and_then(|e| e.reveal.take()) else { return Ok(()) };
        self.aside(|a| {
            a.bring_into_sight(0, &key);
            a.desk.changed = true;
            a.refresh_desk()
        })
    }

    /// The timers of the editor.
    pub fn editor_tick(&mut self, id: usize) -> Result<()> {
        match id {
            EDITED => self.edits_rest(),
            _ => self.end_swing(),
        }
        Ok(())
    }

    /// The entry of a list in the control panel that was clicked.
    pub fn entry(&self, who: &Who) -> Option<Record> {
        let p = self.panel.as_ref()?;
        debug_assert_eq!(who.panel, MAIN);
        p.session.entry(p.live.skin(), &who.key).cloned()
    }
}
