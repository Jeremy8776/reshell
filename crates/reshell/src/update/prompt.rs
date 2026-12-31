//! The small window in the corner with a question: may Reshell look for new versions, or, there is one. It is a panel from
//! a skin that is built into the program, on a desk of its own, like the control panel. It never takes the keyboard, and
//! a full-screen program hides it. Whoever uses the keyboard finds the same in the settings of the control panel.
use super::Offer;
use crate::app::App;
use crate::desk::{Desk, Seat};
use reshell_skin::{Action, Record, Skin, Switch, Val, Who};
use std::path::PathBuf;
use windows::core::Result;

const SKIN: &str = include_str!("prompt.toml");
/// The only panel in it.
const MAIN: usize = 0;

/// Whoever has changed one of them has to know before the update.
pub const REPLACES: &str = "An update replaces the skins that come with Reshell. If you have changed one of them, press \
                            \"Make a copy\" on its page in the control panel first. Copies stay. Without one, your old \
                            files go into the folder \"replaced\" of Reshell's own folder.";

fn skin() -> std::result::Result<Skin, String> {
    reshell_skin::parse(SKIN).map_err(|e| format!("The window about new versions is broken: {e}"))
}

fn values(offer: Offer) -> Record {
    let (title, text) = match offer {
        Offer::May => (
            "May Reshell look for new versions?".into(),
            "It would ask GitHub once a day which version is the newest, and tell you here. GitHub sees your internet \
             address, as every website does, and nothing else about you or this computer. Nothing is downloaded. You can \
             change this in the settings."
                .into(),
        ),
        Offer::Newer(v) => {
            (format!("Reshell {v} is out"), format!("You have {}. {REPLACES}", env!("CARGO_PKG_VERSION")))
        }
    };
    Record::from([
        ("title".into(), Val::Text(title)),
        ("text".into(), Val::Text(text)),
        ("may".into(), Val::Flag(offer == Offer::May)),
    ])
}

impl App {
    /// Show it, or change what it says.
    pub(super) fn offer(&mut self, offer: Offer) -> Result<()> {
        if self.updates.prompt.is_none() {
            let skin = match skin() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{e}");
                    return Ok(());
                }
            };
            self.numbers += 1;
            // The name is only for messages. There is no such file.
            let mut desk = Desk::new(PathBuf::from("new versions"), skin, self.numbers);
            (desk.own, desk.ever, desk.shown) = (true, true, true);
            self.updates.prompt = Some(Box::new(desk));
        }
        self.switch_offer(Switch::On, values(offer))
    }

    /// The person has answered.
    pub(super) fn end_offer(&mut self) {
        // Only closing it can fail, and then it is not there either.
        let _ = self.switch_offer(Switch::Off, Record::new());
    }

    fn switch_offer(&mut self, to: Switch, values: Record) -> Result<()> {
        let main = self.screens.iter().find(|s| s.primary).or(self.screens.first()).map(|s| s.id);
        self.at(Seat::Prompt, |a| {
            let Some(screen) = main else { return Ok(()) };
            a.desk.session.my.extend(values);
            let key = format!("{}@{screen}", a.desk.live.skin().panels[MAIN].name);
            a.run(
                &[Action::Panel(to, MAIN)],
                &Who { panel: MAIN, screen, key, app: None, event: Record::new() },
            );
            Ok(())
        })
    }

    /// Bring it up to date. When it is closed and gone, so is everything about it.
    pub fn refresh_offer(&mut self) -> Result<()> {
        // It does not matter to the control panel what this one does.
        let risen = self.risen;
        self.at(Seat::Prompt, App::refresh_desk)?;
        self.risen = risen;
        let gone = |p: &Desk| !p.session.is_open(p.live.skin(), MAIN) && !p.visible();
        if let Some(p) = self.updates.prompt.take_if(|p| gone(p)) {
            self.stop(p.timer());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::Version;
    use reshell_skin::Name;

    #[test]
    fn its_skin_works_and_takes_no_keys() {
        let skin = skin().unwrap();
        assert_eq!(skin.panels.len(), 1);
        assert!(!skin.panels[MAIN].keys);
        // `App::obey_update` answers each of them.
        let used: Vec<&str> = skin.runs(MAIN).into_iter().collect();
        assert_eq!(used, ["update_later", "update_no", "update_page", "update_skip", "update_yes"]);
        for offer in [Offer::May, Offer::Newer(Version::mine())] {
            let given = values(offer);
            for n in skin.names() {
                assert!(!matches!(n, Name::My(n) if !given.contains_key(n)), "{n:?}");
            }
        }
    }

    #[test]
    fn it_says_what_happens() {
        let text = |o| values(o)["text"].show();
        assert!(text(Offer::Newer(Version::mine())).contains("replaces the skins"));
        assert!(text(Offer::May).contains("GitHub sees your internet address"));
    }
}
