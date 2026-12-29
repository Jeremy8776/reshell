//! What waits for an answer of the person: `from = "questions"`, and `"answer 1"` for the first button of one. They come from
//! notifications with buttons and from programs that ask Reshell directly, and a skin sees no difference.
use crate::check::controls;
use crate::control::Control;
use crate::effect::Effect;
use crate::feed::{MOST_BUTTONS, Origin};
use crate::read_feed::listed;
use crate::reader::Reader;
use crate::session::{Session, Who};
use crate::skin::{Action, Skin};

impl Skin {
    pub(crate) fn has_questions(&self, feed: &str) -> bool {
        self.feed(feed).is_some_and(|f| f.from == Origin::Questions)
    }
}

/// `answer 2`: the number of the button. Only a click does it, never a timer, a script or a change of something.
pub fn read(key: &str, text: &str, with: &str) -> Result<Action, String> {
    if key != "click" {
        return Err(format!("\"{text}\" only works in on.click"));
    }
    match with.parse() {
        Ok(n) if (1..=MOST_BUTTONS).contains(&n) => Ok(Action::Answer(n)),
        _ => Err(format!(
            "answer needs the number of a button, from 1 to {MOST_BUTTONS}, such as \"answer 1\""
        )),
    }
}

/// `"answer 1"`, and `"dismiss item"` in such a list.
pub fn check(rd: &Reader, skin: &Skin, at: usize, a: &Action) {
    let some = listed(skin, &|n| skin.has_questions(n));
    if some {
        controls(rd, skin, at, Control::Answers);
    } else if let Action::Answer(n) = a {
        rd.report(at, format!("\"answer {n}\" only works in a list of a source with from = \"questions\""));
    }
}

impl Session {
    pub(crate) fn answer(&mut self, skin: &Skin, who: &Who, button: usize) {
        let its = self.file(skin, &who.key).filter(|f| skin.has_questions(&f.0)).map(|f| f.2.id);
        self.effects.extend(its.map(|id| Effect::Answer(id, button)));
    }
}
