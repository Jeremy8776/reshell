//! Layouts: which skins are on, where their panels stand, and which themes they have, under a name. The person saves
//! what is there now and comes back to it later, for work and for the evening.
//!
//! - A layout is a copy. What happens to the panels afterwards changes nothing in it until it is saved over.
//! - What was there before another one was chosen is kept as well, so one click goes back.
//! - Of Windows only that is in it which the person has added themselves, see `also`. The taskbar and the icons on the desktop
//!   stay as they are.
use crate::also::Also;
use crate::app::App;
use crate::home;
use crate::kept::Places;
use crate::settings::quoted;
use crate::store;
use crate::theme::{Pick, Picks, pick_of, picks_in, same_picks, with_packs};
use crate::watch::plain;
use std::path::{Path, PathBuf};
use toml::de::{DeTable, DeValue};

const NAME: &str = "layouts.toml";
/// More than fit into a menu.
pub const MOST: usize = 24;
const LONGEST: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub name: String,
    /// The skins that are on, in the order in which they were switched on. Bars stand in this order.
    pub skins: Vec<PathBuf>,
    pub places: Places,
    /// The one that lies over all of them.
    pub theme: Option<PathBuf>,
    /// And what single ones have in place of it.
    pub picks: Picks,
    /// What it does to the sound, the screens and programs.
    pub also: Also,
}

#[derive(Debug, Default, PartialEq)]
pub struct Layouts {
    pub all: Vec<Layout>,
    /// How it was before the last one was chosen. It has no name.
    pub before: Option<Layout>,
    /// The name of the one that was chosen or saved last. It may have changed since then.
    pub now: Option<String>,
}

impl Layout {
    /// The same skins in the same places and colours. The name makes no difference, and neither does what it also does.
    pub fn same(&self, other: &Layout) -> bool {
        let skins = |l: &Layout| l.skins.iter().map(|s| plain(s)).collect::<Vec<_>>();
        let theme = |l: &Layout| l.theme.as_deref().map(plain);
        skins(self) == skins(other)
            && theme(self) == theme(other)
            && same_picks(&self.picks, &other.picks)
            && self.places.same(&other.places)
    }

    fn parse(t: &DeTable) -> Option<(Layout, bool)> {
        let text = |n: &str| t.get(n)?.get_ref().as_str();
        let (places, whole) = Places::parse_in(t);
        let list = t.get("skins")?.get_ref().as_array()?;
        let skins: Vec<PathBuf> = list.iter().filter_map(|v| Some(v.get_ref().as_str()?.into())).collect();
        let whole = whole && skins.len() == list.len();
        let name = text("name").unwrap_or_default().into();
        let (picks, all) = match t.get("skin_themes").map(|v| v.get_ref().as_table()) {
            None => (vec![], true),
            Some(p) => p.map_or((vec![], false), picks_in),
        };
        let whole = whole && all;
        let (also, all) = Also::parse(t);
        let theme = text("theme").map(PathBuf::from);
        Some((Layout { name, skins, places, theme, picks, also }, whole && all))
    }

    /// Below its heading in the file. `group` is that heading, for the places.
    fn lines(&self, group: &str) -> String {
        let path = |p: &Path| quoted(&p.display().to_string());
        let mut out =
            if self.name.is_empty() { String::new() } else { format!("name = {}\n", quoted(&self.name)) };
        out += &format!("skins = [{}]\n", self.skins.iter().map(|s| path(s)).collect::<Vec<_>>().join(", "));
        out += &self.theme.iter().map(|t| format!("theme = {}\n", path(t))).collect::<String>();
        if !self.picks.is_empty() {
            let one = |p: &(PathBuf, Pick)| format!("{} = {}", path(&p.0), quoted(&p.1.text()));
            let all: Vec<String> = self.picks.iter().map(one).collect();
            out += &format!("skin_themes = {{ {} }}\n", all.join(", "));
        }
        out += &self.also.lines();
        out + &self.places.text(&format!("{group}.panel"))
    }
}

/// A name as it can be kept, or what is wrong with it.
pub fn name_of(typed: &str) -> Result<String, String> {
    let name: String = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.chars().count() {
        0 => Err("Give it a name first, such as Work.".into()),
        n if n > LONGEST => Err(format!("The name is too long. {LONGEST} letters are the most.")),
        _ if name.contains(char::is_control) => {
            Err("There is something in this name that is no letter.".into())
        }
        _ => Ok(name),
    }
}

impl Layouts {
    pub fn read(folder: &Path) -> Layouts {
        let text = store::read(folder, NAME);
        let (layouts, whole) = Layouts::parse(&text);
        if !whole {
            eprintln!("Not all of {} makes sense, so some layouts are missing", folder.join(NAME).display());
        }
        layouts
    }

    /// What makes sense, and whether that was everything.
    fn parse(text: &str) -> (Layouts, bool) {
        let Ok(file) = DeTable::parse(text) else { return (Layouts::default(), false) };
        let file = file.get_ref();
        let mut whole = true;
        let mut one = |v: &DeValue| {
            let l = v.as_table().and_then(Layout::parse);
            whole &= l.as_ref().is_some_and(|l| l.1);
            l.map(|l| l.0)
        };
        let before = file.get("before").and_then(|v| one(v.get_ref()));
        let list = file.get("layout").and_then(|v| v.get_ref().as_array());
        let mut all: Vec<Layout> = vec![];
        for l in list.into_iter().flatten().filter_map(|v| one(v.get_ref())) {
            if name_of(&l.name).is_ok_and(|n| n == l.name) && !all.iter().any(|o| o.name == l.name) {
                all.push(l);
            }
        }
        whole &=
            list.is_none_or(|l| l.len() == all.len()) && (list.is_some() || !file.contains_key("layout"));
        let now = file.get("now").and_then(|v| v.get_ref().as_str()).map(String::from);
        (Layouts { all, before, now }, whole)
    }

    fn write(&self, folder: &Path) -> Result<(), String> {
        let mut text = String::from("# Your layouts. Reshell writes this file.\n");
        text += &self.now.iter().map(|n| format!("now = {}\n", quoted(n))).collect::<String>();
        text += &self.before.iter().map(|b| format!("\n[before]\n{}", b.lines("before"))).collect::<String>();
        text += &self.all.iter().map(|l| format!("\n[[layout]]\n{}", l.lines("layout"))).collect::<String>();
        store::write(folder, NAME, &text, |old| Layouts::parse(old).1)
    }

    pub fn find(&self, name: &str) -> Option<&Layout> {
        self.all.iter().find(|l| l.name == name)
    }

    /// Keep this under a new name.
    fn add(&mut self, typed: &str, what: Layout) -> Result<(), String> {
        let name = name_of(typed)?;
        if self.all.iter().any(|l| l.name.to_lowercase() == name.to_lowercase()) {
            return Err(format!("There is one called {name} already. To change that one, click Save over."));
        }
        if self.all.len() >= MOST {
            return Err(format!("There are {MOST} layouts, and that is the most. Delete one first."));
        }
        self.now = Some(name.clone());
        self.all.push(Layout { name, ..what });
        Ok(())
    }
}

/// Which of the skins that are on have to go first, and which come then, so that they are on in this order. What stays
/// on is not touched, or everything would blink.
fn steps(on: &[PathBuf], wanted: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let is = |a: &PathBuf, b: &PathBuf| plain(a) == plain(b);
    let staying: Vec<&PathBuf> = on.iter().filter(|o| wanted.iter().any(|w| is(o, w))).collect();
    let keep = staying.iter().zip(wanted).take_while(|(a, b)| is(a, b)).count();
    let stays = |o: &&PathBuf| staying[..keep].iter().any(|s| is(s, o));
    (on.iter().filter(|o| !stays(o)).cloned().collect(), wanted[keep..].to_vec())
}

impl App {
    /// How everything is now.
    pub fn layout_now(&self) -> Layout {
        let skins = self.skins_to_keep();
        let places = self.kept.only(&skins);
        let all = with_packs(&skins).into_iter();
        let picks = all.filter_map(|s| self.themes.pick(&s).cloned().map(|p| (s, p))).collect();
        let theme = self.themes.chosen().cloned();
        Layout { name: String::new(), skins, places, theme, picks, also: Also::default() }
    }

    pub fn keep_layouts(&mut self) -> Result<(), String> {
        self.news_for_panel = true;
        self.layouts.write(&home::folder())
    }

    pub fn save_layout(&mut self, typed: &str) -> Result<(), String> {
        let now = self.layout_now();
        self.layouts.add(typed, now)?;
        self.keep_layouts()
    }

    /// What it also does stays as it was: that is chosen, and not looked up.
    pub fn save_layout_over(&mut self, name: &str) -> Result<(), String> {
        let now = self.layout_now();
        if let Some(l) = self.layouts.all.iter_mut().find(|l| l.name == name) {
            *l = Layout { name: name.into(), also: std::mem::take(&mut l.also), ..now };
            self.layouts.now = Some(name.into());
        }
        self.keep_layouts()
    }

    pub fn delete_layout(&mut self, name: &str) -> Result<(), String> {
        self.layouts.all.retain(|l| l.name != name);
        if self.layouts.now.as_deref() == Some(name) {
            self.layouts.now = None;
        }
        self.keep_layouts()
    }

    /// Turn everything to this layout. `None`: to how it was before the last one. What could not be done is in the
    /// answer, for the person to read; the rest is done all the same.
    pub fn choose_layout(&mut self, name: Option<&str>) -> Result<Vec<String>, String> {
        self.turn_to_layout(name, true)
    }

    /// `programs`: it may open and close some. That takes a click of the person, and a command from outside is none.
    pub fn turn_to_layout(&mut self, name: Option<&str>, programs: bool) -> Result<Vec<String>, String> {
        let to = match name {
            Some(n) => self.layouts.find(n),
            None => self.layouts.before.as_ref(),
        };
        let Some(mut to) = to.cloned() else { return Ok(vec![]) };
        let mut notes = vec![];
        if !programs && to.also.drop_programs() {
            notes.push("Its programs stay as they are, because a command opens and closes none.".into());
        }
        let (there, gone): (Vec<PathBuf>, Vec<PathBuf>) = to.skins.iter().cloned().partition(|s| s.is_file());
        if there.is_empty() && !gone.is_empty() {
            return Err("None of its skins are there any more, so everything stays as it is.".into());
        }
        notes.extend(gone.iter().map(|g| format!("This skin is not there any more: {}", g.display())));
        let was = self.layout_now();
        // After a safe start some may wait. This says what becomes of them.
        let waited = self.holds_back();
        self.nothing_waits();
        // What is not saved yet belongs to the old one.
        self.end_editor();
        self.kept.take(&there, &to.places);
        // Before they are switched on, so that they show up in their colours. Skins that are not in it keep theirs.
        let was_picked = self.themes.picks.clone();
        with_packs(&there).iter().for_each(|s| self.themes.set_pick(s, pick_of(&to.picks, s).cloned()));
        let (off, on) = steps(&self.switched_on(), &there);
        off.iter().for_each(|f| notes.extend(self.switch_skin(f, false).err()));
        if !self.desk.on && self.desk.shown {
            // The chosen skin keeps its desk. It may come back at once in another order, and has to begin anew.
            self.desk.clear();
        }
        on.iter().for_each(|f| notes.extend(self.switch_skin(f, true).err()));
        if waited {
            notes.extend(self.remember_skins().err());
        }
        self.stand_anew(&was.places);
        if !same_picks(&was_picked, &self.themes.picks) {
            self.lay_theme();
            notes.extend(self.remember_picks().err());
        }
        if to.theme.as_ref() != self.themes.chosen() {
            match &to.theme {
                Some(t) if !t.is_file() => {
                    notes.push(format!("Its theme is not there any more: {}", t.display()));
                }
                _ => notes.extend(self.choose_theme(to.theme.clone()).err()),
            }
        }
        let (also, late) = self.do_also(&to.also);
        notes.extend(late);
        // Choosing the same one again only puts it right, and the way back stays.
        let anew = name.is_none() || self.layouts.now.as_deref() != name;
        if !was.same(&to) || anew && !to.also.is_empty() {
            self.layouts.before = Some(Layout { also, ..was });
        }
        self.layouts.now = name.map(String::from);
        notes.extend(self.keep_layouts().err());
        Ok(notes)
    }

    /// The panels of the skins whose places are different now are simply there. They do not glide over from the old ones.
    fn stand_anew(&mut self, was: &Places) {
        for s in self.seats() {
            let _ = self.at(s, |a| {
                let its = [a.desk.file.clone()];
                if a.desk.shown && !a.kept.only(&its).same(&was.only(&its)) {
                    let s = &mut a.desk.session;
                    s.spots.clear();
                    s.sizes.clear();
                    s.home.clear();
                    a.desk.views.clear();
                    (a.desk.hold, a.desk.starting, a.desk.changed) = (Default::default(), true, true);
                }
                Ok(())
            });
        }
        self.places_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::At;
    use reshell_skin::Edge;

    fn paths(all: &[&str]) -> Vec<PathBuf> {
        all.iter().map(PathBuf::from).collect()
    }
    fn layout(skins: &[&str]) -> Layout {
        let mut places = Places::default();
        for (i, s) in skins.iter().enumerate() {
            places.keep(Path::new(s), "bar", 7, At::Edge(Edge::Top, i as f32 / 8.0));
            places.keep(Path::new(s), "box", u64::MAX, At::Free(-3.5, 0.1));
        }
        Layout { name: String::new(), skins: paths(skins), places, ..Layout::default() }
    }

    #[test]
    fn they_are_there_again() {
        let folder = std::env::temp_dir().join(format!("reshell-layouts-{}", std::process::id()));
        assert_eq!(Layouts::read(&folder), Layouts::default());
        let mut all = Layouts::default();
        all.add("  Work \"at\"  home ", layout(&[r"E:\it's\a.toml", "b.toml"])).unwrap();
        all.add("Nothing", Layout { theme: Some("t/theme.toml".into()), ..Layout::default() }).unwrap();
        all.before = Some(layout(&["c.toml"]));
        all.all[0].picks = vec![
            (r"E:\it's\a.toml".into(), Pick::File(r"E:\it's\themes\x\theme.toml".into())),
            ("b.toml".into(), Pick::Own),
        ];
        all.all[0].also.light = vec![(7, 40)];
        assert_eq!((&all.all[0].name[..], all.now.as_deref()), ("Work \"at\" home", Some("Nothing")));
        all.write(&folder).unwrap();
        assert_eq!(Layouts::read(&folder), all);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_name_is_there_once_and_can_be_read() {
        let mut all = Layouts::default();
        assert!(
            all.add(" ", Layout::default()).is_err() && all.add(&"x".repeat(41), Layout::default()).is_err()
        );
        all.add("Work", Layout::default()).unwrap();
        assert!(all.add("work", Layout::default()).unwrap_err().contains("Save over"));
        (1..MOST).for_each(|i| all.add(&i.to_string(), Layout::default()).unwrap());
        assert!(all.add("one more", Layout::default()).unwrap_err().contains("Delete"));
    }

    #[test]
    fn a_mistake_takes_only_its_own_layout_away() {
        let good = "[[layout]]\nname='a'\nskins=['x']\n";
        for bad in
            ["[[layout]]\nname='b'\n", "[[layout]]\nskins=[]\n", good, "[[layout]]\nname='c'\nskins=[1]\n"]
        {
            let (all, whole) = Layouts::parse(&format!("{good}{bad}"));
            assert!(!whole && all.find("a").is_some(), "{bad}");
        }
        assert!(!Layouts::parse("layout = 1").1 && !Layouts::parse("x").1);
        assert_eq!(Layouts::parse(""), (Layouts::default(), true));
    }

    #[test]
    fn what_can_stay_stays() {
        let (off, on) = steps(&paths(&["a", "b", "c"]), &paths(&["a", "c", "d"]));
        assert_eq!((off, on), (paths(&["b"]), paths(&["d"])));
        // Bars stand in the order in which their skins are on.
        let (off, on) = steps(&paths(&["a", "b", "c"]), &paths(&["a", "c", "b"]));
        assert_eq!((off, on), (paths(&["b", "c"]), paths(&["c", "b"])));
        assert_eq!(steps(&paths(&["a"]), &[]), (paths(&["a"]), vec![]));
        assert_eq!(steps(&paths(&["a"]), &paths(&["a"])), (vec![], vec![]));
    }

    #[test]
    fn it_is_known_whether_something_has_changed() {
        let (a, mut b) = (layout(&["a", "b"]), layout(&["a", "b"]));
        b.name = "Other".into();
        b.places.0.reverse();
        assert!(a.same(&b), "when a panel was dragged makes no difference");
        b.places.keep(Path::new("a"), "bar", 7, At::Edge(Edge::Top, 0.9));
        assert!(!a.same(&b));
        assert!(!a.same(&Layout { theme: Some("t".into()), ..a.clone() }));
        assert!(!a.same(&Layout { picks: vec![("a".into(), Pick::Own)], ..a.clone() }));
        // The places of others stay as they are.
        let mut kept = layout(&["a", "z"]).places;
        kept.take(&paths(&["a"]), &Places::default());
        assert_eq!(kept.0.len(), 2);
    }
}
