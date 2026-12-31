//! What the control panel says about the skin that the chosen one was made from: a quiet line on its page when that one has changed, and a
//! page with what is new, what collides, and the button that takes it over. The work is done in `base/`.
//!
//! Invariants:
//! - Nothing happens before the button is pressed, and what it does was on the page.
//! - All of a base is read to compare it. That happens when a page of the skin opens, not each time something is said.
use super::facts::text;
use super::shelves::Page;
use crate::app::App;
use crate::base::{self, Change, Place, Plan, State, at, brings, later, sides};
use crate::home;
use crate::watch::plain;
use crate::words::{self, say};
use reshell_skin::{Record, Val};
use std::path::PathBuf;

pub const ORDERS: [&str; 3] = ["base", "base_update", "base_later"];
const PAGE: &str = "base";
/// Places on the page. A maker who wants more takes the terminal.
const MOST: usize = 100;

/// What is known about the base of the chosen skin, for as long as the control panel is open.
#[derive(Default)]
pub struct Shown {
    /// The skin file that it is about. Nothing: it has to be looked at again.
    skin: Option<PathBuf>,
    /// Which one it is and how that stands, as a sentence. Empty: it follows none.
    follows: String,
    /// The state of the base, when it is another one than that of the skin.
    news: Option<u64>,
    /// The person has said "Not now" to that.
    quiet: bool,
    /// What an update would do, or why there can be none. Worked out when the page opens.
    plan: Option<Result<Plan, String>>,
    /// Why the last click did not work.
    note: String,
    /// What the last update has done.
    done: String,
}

impl Shown {
    fn of(skin: &std::path::Path) -> Shown {
        let mut out = Shown { skin: Some(skin.into()), ..Shown::default() };
        match base::look(skin) {
            State::Free => {}
            State::Fault(why) => out.follows = words::of(&why),
            State::Same(r) => {
                out.follows =
                    say!("It follows {base}. That has not changed since.", base = words::of(&r.called()));
                if base::has_conflicts(skin) {
                    out.follows += " ";
                    out.follows += &say!(
                        "Where you and the base had both changed the same, the last update has left it to you: see \
                         base/conflicts.txt in its folder."
                    );
                }
            }
            State::Changed(c) => {
                let base = words::of(&c.old.record.called());
                out.follows = say!("It follows {base}. That has changed since.", base = base);
                let mark = c.now.mark();
                (out.news, out.quiet) = (Some(mark), later::is_put_off(&home::folder(), skin, mark));
            }
        }
        out
    }
}

/// Everything that both pages show.
pub fn values(shown: &Shown) -> Record {
    let plan = shown.plan.as_ref().and_then(|p| p.as_ref().ok());
    let why = shown.plan.as_ref().and_then(|p| p.as_ref().err());
    let rows = |all: &[Place], says: &dyn Fn(&Place) -> String| {
        let row = |(i, p): (usize, &Place)| {
            Record::from([
                ("id".into(), text(i.to_string())),
                ("at".into(), text(words::of(&at(p)))),
                ("says".into(), text(says(p))),
            ])
        };
        Val::List(all.iter().take(MOST).enumerate().map(row).collect())
    };
    let (taken, hits) = plan.map_or((&[][..], &[][..]), |p| (&p.taken, &p.collisions));
    let more = taken.len().saturating_sub(MOST) + hits.len().saturating_sub(MOST);
    let wants = plan.filter(|p| !p.wants.is_empty()).map(|p| {
        let wants = words::all(&p.wants).join("\n•  ");
        say!("After this update the skin will ask you for the first time to") + "\n•  " + &wants
    });
    let nothing = plan.is_some_and(|p| p.taken.is_empty() && p.collisions.is_empty());
    let says = match (more, nothing) {
        (_, true) => say!("Nothing of what has changed makes a difference to your skin."),
        (0, _) => String::new(),
        (1, _) => say!("There is 1 more place. reshell --base shows all of them."),
        (n, _) => say!("There are {n} more places. reshell --base shows all of them.", n = n),
    };
    let news = shown.news.is_some() && shown.done.is_empty();
    Record::from([
        ("base_follows".into(), text(&shown.follows)),
        ("base_news".into(), Val::Flag(news && !shown.quiet)),
        // After "Not now", for who has changed their mind.
        ("base_quiet".into(), Val::Flag(news && shown.quiet)),
        ("base_can".into(), Val::Flag(news && plan.is_some())),
        ("base_note".into(), text(words::of(why.unwrap_or(&shown.note)))),
        ("base_done".into(), text(&shown.done)),
        ("base_taken".into(), rows(taken, &new)),
        ("base_hits".into(), rows(hits, &hit)),
        ("base_more".into(), text(says)),
        ("base_wants".into(), text(wants.unwrap_or_default())),
    ])
}

/// The lines of a skin stay as they are, but for the one that Reshell puts below them when there are more.
fn lines(all: &[String]) -> Vec<String> {
    let ours = |l: &String| ["", "- ", "+ "].iter().any(|s| l.starts_with(&format!("{s}… ")));
    all.iter().map(|l| if ours(l) { words::of(l) } else { l.clone() }).collect()
}

fn new(p: &Place) -> String {
    match &p.what {
        Change::Whole(says) => words::of(says),
        Change::Lines(_) => lines(&brings(p)).join("\n"),
    }
}

fn hit(p: &Place) -> String {
    match &p.what {
        Change::Whole(says) => format!("{}.", words::of(says)),
        Change::Lines(s) => {
            let one = |(title, its): &(&str, Vec<String>)| {
                let its = if its.len() == 1 { vec![words::of(&its[0])] } else { lines(its) };
                format!("{}:\n    {}", words::of(title), its.join("\n    "))
            };
            sides(s).iter().map(one).collect::<Vec<_>>().join("\n")
        }
    }
}

impl App {
    pub(super) fn base_values(&mut self) -> Record {
        let same = |s: &PathBuf| plain(s) == plain(&self.desk.file);
        let ours = matches!(self.browse.page, Page::Skin | Page::Fixed(PAGE));
        if ours && !self.base_page.skin.as_ref().is_some_and(same) {
            self.base_page = Shown::of(&self.desk.file);
            if self.browse.page == Page::Fixed(PAGE) {
                self.plan_base();
            }
        }
        values(&self.base_page)
    }

    /// A page opens, so the base is looked at again.
    pub(super) fn forget_base(&mut self) {
        self.base_page.skin = None;
    }

    fn plan_base(&mut self) {
        let skin = &self.desk.file;
        self.base_page.plan = match base::look(skin) {
            State::Changed(c) => Some(base::plan(skin, &c)),
            _ => None,
        };
    }

    /// True when it was one of these.
    pub(super) fn obey_base(&mut self, order: &str) -> bool {
        if !ORDERS.contains(&order) {
            return false;
        }
        self.base_page.note.clear();
        match order {
            // Everything is read anew for it.
            "base" => self.turn_to(Page::Fixed(PAGE)),
            "base_update" => self.update_base(),
            _ => {
                let put_off =
                    self.base_page.news.map(|m| later::put_off(&home::folder(), &self.desk.file, m));
                self.base_page.quiet = true;
                if let Some(Err(e)) = put_off {
                    self.base_page.note = say!("That is not remembered: {why}", why = words::of(&e));
                } else if self.browse.page != Page::Skin {
                    self.turn_to(Page::Skin);
                }
            }
        }
        self.news_for_panel = true;
        true
    }

    /// The files change, and the skin follows them like after any other change. So nothing starts again.
    fn update_base(&mut self) {
        let Some(Ok(plan)) = &self.base_page.plan else { return };
        match plan.update(&home::folder()) {
            Ok(kept) => {
                let mut done = vec![say!("Your skin has the new version of its base now.")];
                if !plan.collisions.is_empty() {
                    done.push(say!(
                        "Where both had changed the same, yours stayed. These places are in base/conflicts.txt too."
                    ));
                }
                done.push(say!("The files from before are in {folder}.", folder = kept.display()));
                self.base_page.done = done.join(" ");
            }
            Err(e) => {
                // It was changed in between, so what the page says may be wrong.
                self.plan_base();
                self.base_page.note = e;
            }
        }
    }
}

/// For the tests of the pages: a base with a lot of news.
#[cfg(test)]
pub fn made() -> Record {
    use reshell_skin::merge::Spot;
    let long = || {
        vec!["color = \"a line that is longer than anybody would write it, or so one hopes\"".repeat(3); 9]
    };
    let spot = Spot {
        line: 1200,
        under: "[part.a_long_name.when.\"hover\"]".into(),
        had: long(),
        has: long(),
        mine: long(),
    };
    let place = |what| Place { file: "themes/a folder with a long name/theme.toml".into(), what };
    let all = vec![
        place(Change::Lines(spot)),
        place(Change::Whole("is new")),
        place(Change::Whole("is another one now")),
    ];
    let plan =
        Plan::told(all.clone(), all, vec!["show the names of the files in \"Documents\"".repeat(3); 3]);
    let words = "Something about it in many words. ".repeat(6);
    let mut out = values(&Shown {
        skin: None,
        follows: words.clone(),
        news: Some(1),
        plan: Some(Ok(plan)),
        note: words.clone(),
        ..Shown::default()
    });
    out.insert("base_more".into(), text(words));
    out
}
