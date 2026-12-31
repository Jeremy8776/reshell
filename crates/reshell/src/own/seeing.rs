//! How the person sees skins, for the control panel: how large they are, and whether the mouse goes through one. The parts are in
//! `seeing.toml`. What it means on the screen is in `zoom.rs` and `through.rs` beside this folder.
use super::facts::{Facts, text};
use crate::app::App;
use crate::menu;
use crate::words::say;
use crate::zoom;
use reshell_skin::{Passing, Record, Val};

/// What its buttons can order. The last two are about all skins.
pub const ORDERS: [&str; 6] = ["zoom_less", "zoom_more", "zoom_usual", "through", "all_less", "all_more"];

fn back() -> String {
    say!(
        "To get back, click the icon of Reshell beside the clock, open this page and press the button below."
    )
}

fn size(f: &Facts) -> String {
    let (all, now) = (f.zooms.for_all(), f.zooms.of(f.chosen));
    match f.zooms.own(f.chosen) {
        Some(_) => {
            say!("{now}%. All others without a size of their own are at {all}%.", now = now, all = all)
        }
        None => say!("{now}%, like all skins. It can have a size of its own.", now = now),
    }
}

/// What the page says about the mouse, and whether it has the button.
fn mouse(passing: Passing, on: bool) -> (String, bool) {
    if on {
        return (say!("Clicks go through it to what is below.") + " " + &back(), true);
    }
    let can =
        |lost: String| ([say!("Clicks can go through it to what is below."), lost, back()].join(" "), true);
    match passing {
        Passing::Fine => can(say!("Its own menu cannot be reached.")),
        Passing::Loses => can(say!("Its buttons do nothing then, and its own menu cannot be reached.")),
        Passing::Bar => (say!("Clicks cannot go through it: its bar has something to press."), false),
        Passing::Hides => (
            say!("Clicks cannot go through it: its bar slides away, and only the mouse calls it back."),
            false,
        ),
        Passing::Window => {
            let why = say!(
                "Clicks cannot go through it: it has a window of its own, which has to be moved and closed."
            );
            (why, false)
        }
    }
}

pub fn values(f: &Facts) -> Record {
    let now = f.zooms.of(f.chosen);
    let (says, can) = mouse(f.passing, f.through);
    let others = match f.zooms.skins.len() {
        0 => say!("On top of the scale of the screen. The page of a skin can give it another size."),
        1 => say!("On top of the scale of the screen. One skin has a size of its own, on its page."),
        n => {
            say!(
                "On top of the scale of the screen. {n} skins have a size of their own, on their pages.",
                n = n
            )
        }
    };
    Record::from([
        ("zoom_text".into(), text(size(f))),
        ("zoom_own".into(), Val::Flag(f.zooms.own(f.chosen).is_some())),
        ("zoom_least".into(), Val::Flag(now <= zoom::LEAST)),
        ("zoom_most".into(), Val::Flag(now >= zoom::MOST)),
        ("zoom_all".into(), Val::Num(f.zooms.for_all() as f64)),
        ("zoom_all_text".into(), text(others)),
        ("through_text".into(), text(says)),
        ("through_can".into(), Val::Flag(can)),
        (
            "through_button".into(),
            text(if f.through { say!("Take clicks again") } else { say!("Let clicks through") }),
        ),
    ])
}

/// The size after this order. `None`: it is at the end already.
fn after(order: &str, now: u16) -> Option<u16> {
    zoom::step(now, order.ends_with("_more"))
}

impl App {
    /// Do what was clicked. False: it was about something else.
    pub(super) fn obey_seeing(&mut self, order: &str) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        let file = self.desk.file.clone();
        let done = match order {
            "zoom_usual" => self.choose_zoom(&file, None),
            "through" => {
                let on = self.goes_through(&file);
                // The page has no button for it then, but it may be older than the skin.
                if !on && !mouse(self.desk.live.skin().passing(), false).1 {
                    return true;
                }
                self.choose_through(&file, !on)
            }
            "all_less" | "all_more" => {
                after(order, self.zooms.for_all()).map_or(Ok(()), |p| self.choose_zoom_for_all(p))
            }
            _ => after(order, self.zooms.of(&file)).map_or(Ok(()), |p| self.choose_zoom(&file, Some(p))),
        };
        if let Err(e) = done {
            menu::tell(self.control.0, &e);
        }
        self.news_for_panel = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use crate::zoom::Zooms;

    #[test]
    fn the_page_says_which_size_counts() {
        let zooms = |all, own: Option<u16>| Zooms {
            all,
            skins: own.map(|p| ("skins/mine/skin.toml".into(), p)).into_iter().collect(),
        };
        let of = |z: &Zooms| {
            let v = values(&Facts { zooms: z, ..facts(&[], None) });
            (v["zoom_text"].show(), v["zoom_own"].holds(), v["zoom_most"].holds())
        };
        assert_eq!(of(&zooms(None, None)).0, "100%, like all skins. It can have a size of its own.");
        assert!(of(&zooms(Some(125), None)).0.starts_with("125%, like all"));
        let own = of(&zooms(Some(125), Some(300)));
        assert_eq!(own, ("300%. All others without a size of their own are at 125%.".into(), true, true));
    }

    #[test]
    fn the_buttons_take_a_step() {
        assert_eq!([after("zoom_more", 100), after("all_less", 100)], [Some(110), Some(90)]);
        assert_eq!([after("all_more", 300), after("zoom_less", 50)], [None, None]);
    }

    #[test]
    fn clicks_go_through_only_where_there_is_a_way_back() {
        for (p, can) in [
            (Passing::Fine, true),
            (Passing::Loses, true),
            (Passing::Bar, false),
            (Passing::Hides, false),
            (Passing::Window, false),
        ] {
            let (says, has) = mouse(p, false);
            assert_eq!(has, can, "{p:?}");
            assert_eq!(says.contains("beside the clock"), can, "it says how to get back: {says}");
            // Whatever has become of the skin since, what is on can be switched off.
            assert!(mouse(p, true).1);
        }
        assert!(mouse(Passing::Loses, false).0.contains("buttons do nothing"));
    }
}
