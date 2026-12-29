//! What the person fills in for a skin, on its page in the control panel: a town, a choice, a folder or a key.
//!
//! Invariants:
//! - Only the person changes an answer, here. No skin can reach any of this.
//! - A secret comes from the clipboard and is never shown again, not even in part. The page only says that there is one.
use super::facts::{Facts, text};
use crate::app::App;
use crate::clipboard;
use crate::menu;
use crate::watch::plain;
use reshell_skin::{Ask, AskKind, Record, Val, Who};
use std::path::Path;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, w};

/// What its buttons do.
pub const ORDERS: [&str; 4] = ["fill_next", "fill_folder", "fill_paste", "fill_remove"];

/// One question of the skin, and what is known about it.
#[derive(Clone)]
pub struct Field<'a> {
    pub ask: &'a Ask,
    /// What counts now. Of a secret only that there is one.
    pub answer: Option<String>,
    /// The person has said it, so it is not the default.
    pub said: bool,
    /// A source waits for it.
    pub waits: bool,
}

/// Which line of the page it is. Two skins can ask for the same name.
fn line(skin: &Path, name: &str) -> String {
    format!("{}|{name}", plain(skin))
}

pub fn fields(f: &Facts) -> Vec<Record> {
    let one = |q: &Field| {
        let (a, is) = (q.ask, |k: bool| Val::Flag(k));
        let shown = if a.secret() { String::new() } else { q.answer.clone().unwrap_or_default() };
        let says = match &a.kind {
            AskKind::Secret { to } if q.answer.is_some() => format!("It is filled in. Only {to} gets it."),
            AskKind::Secret { to } => format!("Copy it, then paste it here. Only {to} gets it."),
            _ if q.waits => "Not filled in yet.".into(),
            _ => String::new(),
        };
        Record::from([
            ("id".into(), text(line(f.chosen, &a.name))),
            ("ask".into(), text(&a.name)),
            ("label".into(), text(&a.label)),
            ("shown".into(), text(&shown)),
            ("was".into(), text(&shown)),
            ("says".into(), text(says)),
            ("choice".into(), is(matches!(a.kind, AskKind::Choice(_)))),
            ("folder".into(), is(a.kind == AskKind::Folder)),
            ("secret".into(), is(a.secret())),
            ("said".into(), is(q.said)),
        ])
    };
    f.fills.iter().map(one).collect()
}

pub fn note(f: &Facts) -> &'static str {
    match f.fills.iter().any(|q| q.waits) {
        true => "Some of what this skin shows waits until this is filled in.",
        false => {
            "This stays on this computer. It is not in the skin, so whoever gets a copy of it does not see it."
        }
    }
}

impl App {
    /// The questions of the chosen skin.
    pub(super) fn fills(&self) -> Vec<Field<'_>> {
        let d = &self.desk;
        let one = |ask| {
            let said = self.answers.of(&d.file, ask);
            let answer = ask.answer(said.as_deref());
            Field { ask, said: said.is_some(), answer, waits: d.filled.missing.contains(&ask.name) }
        };
        d.live.skin().ask.iter().map(one).collect()
    }

    /// Something typed counts as soon as its field is left. `now`: also when somebody is still in it, because something
    /// else happens next.
    pub fn follow_fills(&mut self, now: bool) {
        let Some(p) = &mut self.panel else { return };
        let focus = p.session.focus.as_ref().and_then(|f| p.session.entry(p.live.skin(), &f.key));
        let busy = focus.and_then(|r| r.get("id")).filter(|_| !now).cloned();
        let Some(Val::List(rows)) = p.session.my.get_mut("fills") else { return };
        let typed = rows.iter_mut().find(|r| r.get("shown") != r.get("was") && r.get("id") != busy.as_ref());
        let Some(r) = typed else { return };
        let get = |n: &str| r.get(n).map(Val::show).unwrap_or_default();
        let (id, name, is) = (get("id"), get("ask"), get("shown"));
        // Once is enough, also when it cannot be kept.
        let was = r.get("was").cloned().unwrap_or_default();
        r.insert("shown".into(), was);
        self.news_for_panel = true;
        if id == line(&self.desk.file, &name) {
            self.fill(&name, &is);
        }
    }

    /// Keep an answer of the person. Empty: there is none any more.
    fn fill(&mut self, name: &str, typed: &str) {
        let Some(ask) = self.desk.live.skin().asked(name).cloned() else { return };
        let file = self.desk.file.clone();
        let done = match typed.trim().is_empty() {
            true => self.answers.remove(&file, name),
            false => self.answers.set(&file, &ask, typed),
        };
        match done {
            Ok(()) => self.answers_changed(),
            Err(e) => menu::tell(self.control.0, &format!("{}: {e}.", ask.label)),
        }
    }

    /// True when it was one of these.
    pub(super) fn obey_fill(&mut self, order: &str, who: &Who) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        let row = self.entry(who);
        let name = row.and_then(|r| r.get("ask").map(Val::show)).unwrap_or_default();
        let Some(ask) = self.desk.live.skin().asked(&name).cloned() else { return true };
        let new = match (order, &ask.kind) {
            ("fill_next", AskKind::Choice(all)) => {
                let is = ask.answer(self.answers.of(&self.desk.file, &ask).as_deref());
                let at = all.iter().position(|c| Some(c) == is.as_ref());
                all.get(at.map_or(0, |i| (i + 1) % all.len())).cloned()
            }
            ("fill_folder", _) => {
                let owner = self.panel.as_ref().and_then(|p| p.views.first()).map(|v| v.input().0);
                choose_folder(owner.unwrap_or(self.control.0), &ask.label)
            }
            ("fill_paste", _) => {
                clipboard::get(self.control.0).filter(|t| !t.trim().is_empty()).or_else(|| {
                    menu::tell(
                        self.control.0,
                        &format!("{}: there is no text to paste. Copy it first.", ask.label),
                    );
                    None
                })
            }
            ("fill_remove", _) => Some(String::new()),
            _ => None,
        };
        if let Some(new) = new {
            self.fill(&name, &new);
        }
        self.news_for_panel = true;
        true
    }
}

/// Windows' own window for it. `None`: the person has changed their mind.
fn choose_folder(owner: HWND, title: &str) -> Option<String> {
    // SAFETY: plain calls of COM on the thread that has the windows.
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = d.SetTitle(&HSTRING::from(title));
        let _ = d.SetOkButtonLabel(w!("Choose this folder"));
        d.Show(Some(owner)).ok()?;
        let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as _));
        path
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;

    #[test]
    fn a_secret_is_never_on_the_page() {
        let src = "[permissions]\nweb=['a.example']\n[ask.town]\nlabel='Town'\n[ask.key]\nkind='secret'\nto='a.example'";
        let skin = reshell_skin::parse(src).unwrap_or_else(|e| panic!("{e}"));
        let field = |n: &str, answer: Option<&str>| {
            let answer = answer.map(String::from);
            Field { ask: skin.asked(n).unwrap(), said: answer.is_some(), waits: answer.is_none(), answer }
        };
        let f = Facts { fills: vec![field("town", None), field("key", Some("hunter2"))], ..facts(&[], None) };
        let all = fields(&f);
        assert!(!format!("{all:?}").contains("hunter2"));
        assert_eq!(all[0]["says"].show(), "Not filled in yet.");
        assert_eq!(all[1]["says"].show(), "It is filled in. Only a.example gets it.");
        assert!(note(&f).contains("waits"));
        assert_ne!(line(Path::new("a/skin.toml"), "town"), line(Path::new("b/skin.toml"), "town"));
    }
}
