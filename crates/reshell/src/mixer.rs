//! The sound of each program, the outputs and the microphones, for the skins that show them: a number for each, the icon of its
//! program, and passing on what the person does with one.
//!
//! What a skin gets to see is a name. The file of a program and what Windows calls a device stay here. Nothing is changed
//! without the leave of the person for just this, and only by a click or by a slider in their hand.
use crate::app::App;
use crate::file_icons::Whose;
use crate::files::{Card, Files, Seen};
use crate::wanted::About;
use reshell_skin::{Control, Heard, MOST_ENTRIES, Mix, Name, Record, Val};
use reshell_sources::{Answer, Mixed, Voice};

/// From 0 to 1, as a slider shows it. Through its text, or 0.1 would be 0.10000000149.
fn share(level: f32) -> f64 {
    (f64::from(level) * 1000.0).round() / 1000.0
}

fn record(h: Heard, v: &Voice) -> Record {
    Record::from([
        ("name".into(), Val::Text(v.name.clone())),
        ("volume".into(), Val::Num(share(v.level))),
        ("percent".into(), Val::Num((share(v.level) * 100.0).round())),
        ("muted".into(), Val::Flag(v.muted)),
        (if h == Heard::Programs { "playing" } else { "used" }.into(), Val::Flag(v.on)),
    ])
}

/// The values of a source and its entries, without their numbers.
pub fn from_voices(h: Heard, all: &[Voice]) -> (Record, Vec<Record>) {
    let count = ("count".to_string(), Val::Num(all.len() as f64));
    let used = all.iter().find(|v| v.on).filter(|_| h != Heard::Programs).map(|v| record(h, v));
    let mut values = used.unwrap_or_default();
    values.remove("used");
    values.extend([count]);
    (values, all.iter().take(MOST_ENTRIES).map(|v| record(h, v)).collect())
}

fn of(m: &Mixed, h: Heard) -> &[Voice] {
    match h {
        Heard::Programs => &m.programs,
        Heard::Outputs => &m.outputs,
        Heard::Microphones => &m.microphones,
    }
}

impl Files {
    fn voice(&self, h: Heard, v: &Voice) -> Card {
        let whose = match v.id.rsplit_once('\\').filter(|_| h == Heard::Programs) {
            Some((root, file)) => Whose::Own {
                root: root.into(),
                inside: vec![],
                file: file.into(),
                changed: String::new(),
                folder: false,
                ending: "exe".into(),
            },
            None => Whose::Program(String::new()),
        };
        Card {
            id: self.number(("sound", &v.id)),
            file: String::new(),
            below: vec![],
            folder: false,
            picture: self.number(&whose),
            whose,
            stamp: Default::default(),
            notice: None,
            clip: None,
            voice: Some(v.id.clone()),
            found: None,
        }
    }

    /// What a skin gets to see of one of the three.
    pub fn mixed(&self, h: Heard, all: &[Voice]) -> Seen {
        let (values, mut list) = from_voices(h, all);
        let cards: Vec<Card> = all.iter().take(MOST_ENTRIES).map(|v| self.voice(h, v)).collect();
        for (r, c) in list.iter_mut().zip(&cards) {
            r.insert("id".into(), Val::Text(c.id.to_string()));
        }
        (values, list, cards)
    }
}

impl App {
    pub fn mixer_news(&mut self, a: Answer<Mixed>) {
        for h in self.hub.sources.wanted.mixer.clone() {
            let got = a.as_ref().map(|m| self.files.mixed(h, of(m, h))).map_err(String::clone);
            self.learnt(About::Mixer(h), got);
        }
    }

    /// The person lets this skin change the sound. The first time that is a question.
    fn may_mix(&mut self) -> bool {
        // The skin was checked for this, but it costs nothing to be sure.
        self.desk.live.skin().asks.controls.contains(&Control::Mixer) && self.allowed()
    }

    fn voice_of(&self, id: u64) -> Option<String> {
        self.hub.sources.cards().find(|c| c.id == id)?.voice.clone()
    }

    pub fn mix(&mut self, m: Mix) {
        if !self.may_mix() {
            return;
        }
        let voice = |id| self.voice_of(id);
        match m {
            Mix::Mute(id) => {
                let Some(v) = voice(id) else { return };
                self.hub.sources.mixer.mute(v);
            }
            Mix::Use(id) => {
                let Some(v) = voice(id) else { return };
                self.hub.sources.mixer.choose(v);
            }
            Mix::MuteMicrophone => self.hub.sources.mixer.mute_microphone(),
            Mix::NextOutput => self.hub.sources.mixer.next_output(),
        }
    }

    /// Whether the slider with this key and value is the one of a program or a device.
    pub fn sets_voice(&self, key: &str, name: &Name) -> bool {
        self.desk.session.heard_level(self.desk.live.skin(), key, name).is_some()
    }

    /// Pull the slider of a program or a device. `held`: it is in the hand, so the question was asked already. False: nothing is
    /// different.
    pub fn slide_voice(&mut self, key: &str, name: &Name, to: f64, held: bool) -> bool {
        let level = self.desk.session.heard_level(self.desk.live.skin(), key, name);
        let Some((id, _)) = level.filter(|l| l.1 != to) else { return false };
        if !held && !self.may_mix() {
            return false;
        }
        let Some(voice) = self.voice_of(id) else { return false };
        let muted = self.hub.sources.said.values_mut().filter_map(|s| s.turn(id, to)).any(|m| m);
        self.hub.sources.mixer.level(voice.clone(), to as f32);
        if muted {
            // As with the volume of Windows: whoever turns it up wants to hear something.
            self.hub.sources.mixer.mute(voice);
        }
        self.hear(None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(id: &str, name: &str, level: f32, on: bool) -> Voice {
        Voice { id: id.into(), name: name.into(), level, on, muted: false }
    }

    #[test]
    fn a_skin_sees_names_and_numbers_and_no_paths() {
        let f = Files::default();
        let all = [voice(r"C:\Secret\music.exe", "Music", 0.1, true), voice("odd", "Odd", 1.0, false)];
        let (values, list, cards) = f.mixed(Heard::Programs, &all);
        assert_eq!(values, Record::from([("count".into(), Val::Num(2.0))]));
        assert_eq!((&list[0]["volume"], &list[0]["percent"]), (&Val::Num(0.1), &Val::Num(10.0)));
        assert_eq!((&list[0]["playing"], &list[1]["playing"]), (&Val::Flag(true), &Val::Flag(false)));
        assert!(!format!("{values:?}{list:?}").contains("Secret"));
        assert_eq!(list[0]["id"], Val::Text(cards[0].id.to_string()));
        assert_eq!(cards[0].voice.as_deref(), Some(r"C:\Secret\music.exe"));
        let Whose::Own { root, file, .. } = &cards[0].whose else { panic!() };
        assert_eq!((&root[..], &file[..]), (r"C:\Secret", "music.exe"));
    }

    #[test]
    fn the_device_in_use_is_told_by_itself() {
        let all = [voice("{1}", "Speakers", 0.5, false), voice("{2}", "Headphones", 0.25, true)];
        let (values, list) = from_voices(Heard::Outputs, &all);
        assert_eq!((&values["name"], &values["percent"]), (&Val::Text("Headphones".into()), &Val::Num(25.0)));
        assert_eq!((values["count"].clone(), list.len()), (Val::Num(2.0), 2));
        assert!(!from_voices(Heard::Outputs, &all[..1]).0.contains_key("name"), "none is in use");
    }

    #[test]
    fn a_slider_is_where_the_hand_is_before_windows_says_so() {
        let f = Files::default();
        let mut all = [voice("{1}", "Speakers", 0.5, true)];
        all[0].muted = true;
        let (values, list, cards) = f.mixed(Heard::Outputs, &all);
        let id = cards[0].id;
        let mut said = crate::said::Said::default();
        said.news(Ok((values, list, cards)));
        assert_eq!((said.turn(7, 0.8), said.turn(id, 0.0)), (None, Some(false)), "at nothing it stays muted");
        assert_eq!((said.turn(id, 0.8), said.turn(id, 0.9)), (Some(true), Some(false)), "only once");
        let told = said.told(false, &|_| None);
        assert_eq!((&told.list[0]["volume"], &told.list[0]["percent"]), (&Val::Num(0.9), &Val::Num(90.0)));
        assert_eq!((&told.values["volume"], &told.values["muted"]), (&Val::Num(0.9), &Val::Flag(false)));
    }
}
