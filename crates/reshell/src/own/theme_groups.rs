//! The cards on the page with the themes, in groups by what a click on them changes: the skins of one pack, all skins that are
//! on, or a single one. What a click does is in `theme_page.rs`.
//!
//! - The groups of the packs come first, because their themes are made for skins that are on. A pack without themes has none.
//! - A single skin has a card when it has a choice of its own, so that one sees why it looks different. A click takes that back.
//! - The first card of a group is where the page gets the words above it from. So every card of a group has the same.
use super::facts::{Facts, count, text};
use super::packs::{Group, pack_of};
use super::shelf;
use crate::theme::{self, Found, Pick, Themes};
use crate::watch::plain;
use crate::words::say;
use reshell_skin::{Color, Record, Val};
use std::path::{Path, PathBuf};

fn all_skins() -> String {
    say!("All skins")
}
fn single_ones() -> String {
    say!("Skins with their own choice")
}

/// A pack with skins that are on.
#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub folder: PathBuf,
    pub name: String,
    pub icon: Option<PathBuf>,
    pub themes: Vec<Found>,
    pub pick: Option<Pick>,
    /// How many of its skins are on, and how many of those have a choice of their own.
    pub on: usize,
    pub apart: usize,
}

/// A skin that is on and has a choice of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Single {
    pub skin: PathBuf,
    pub name: String,
    /// `None`: its own colours.
    pub theme: Option<Found>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    pub packs: Vec<Pack>,
    pub single: Vec<Single>,
}

impl Groups {
    /// `skins` are all that the list has, `on` the files of those that are on.
    pub fn of(skins: &[shelf::Found], on: &[PathBuf], themes: &Themes) -> Groups {
        let mut out = Groups::default();
        for s in on.iter().filter_map(|f| skins.iter().find(|s| plain(&s.file) == plain(f))) {
            let own = themes.pick(&s.file);
            if let Some(pick) = own {
                let theme = if let Pick::File(f) = pick { Some(theme::look(f.clone())) } else { None };
                let name = if s.name.is_empty() { &s.folder } else { &s.name };
                out.single.push(Single { skin: s.file.clone(), name: name.clone(), theme });
            }
            let (Some(folder), Group::Pack(name)) = (pack_of(&s.file), &s.group) else { continue };
            let known = out.packs.iter().position(|p| plain(&p.folder) == plain(folder));
            let at = known.unwrap_or_else(|| {
                out.packs.push(Pack {
                    folder: folder.into(),
                    name: name.clone(),
                    icon: s.icon.clone(),
                    themes: theme::list_in(&folder.join("themes")),
                    pick: themes.pick(folder).cloned(),
                    on: 0,
                    apart: 0,
                });
                out.packs.len() - 1
            });
            out.packs[at].on += 1;
            out.packs[at].apart += usize::from(own.is_some());
        }
        // One that has lost its themes stays as long as it has a choice, or nobody could take that back.
        out.packs.retain(|p| !p.themes.is_empty() || p.pick.is_some());
        out.packs.iter_mut().for_each(Pack::keep_the_chosen);
        out.packs.sort_by_cached_key(|p| (p.name.to_lowercase(), plain(&p.folder)));
        out.tell_apart();
        out
    }

    /// Two packs can call themselves the same, or like a group of ours. Then the folder says which is which.
    fn tell_apart(&mut self) {
        let names: Vec<String> = self.packs.iter().map(|p| p.name.clone()).collect();
        let ours = [all_skins(), single_ones()];
        for p in &mut self.packs {
            let same = names.iter().filter(|n| **n == p.name).count() > 1;
            if same || ours.contains(&p.name) {
                let folder = p.folder.file_name().unwrap_or_default().to_string_lossy();
                p.name = format!("{} ({folder})", p.name);
            }
        }
    }
}

impl Pack {
    /// The theme that was chosen is among the others, also when its file is gone.
    fn keep_the_chosen(&mut self) {
        if let Some(Pick::File(f)) = &self.pick
            && !self.themes.iter().any(|t| plain(&t.file) == plain(f))
        {
            self.themes.insert(0, theme::look(f.clone()));
        }
    }
    fn chosen(&self) -> Option<&Found> {
        let Some(Pick::File(f)) = &self.pick else { return None };
        self.themes.iter().find(|t| plain(&t.file) == plain(f))
    }
    /// "the 10 skins of Neon that are on"
    fn skins(&self) -> String {
        match self.on {
            1 => say!("the skin of {name} that is on", name = self.name),
            n => say!("the {n} skins of {name} that are on", n = n, name = self.name),
        }
    }
    /// What it has now, below its name.
    fn says(&self, all: Option<&str>) -> String {
        let has = match (&self.pick, self.chosen(), all) {
            (None, _, Some(all)) => say!("{name}, like all skins", name = all),
            (_, Some(t), _) => t.name.clone(),
            _ => say!("The pack's own colours"),
        };
        match self.apart {
            0 => has,
            1 => say!("{theme}. One of its skins has a choice of its own.", theme = has),
            n => say!("{theme}. {n} of its skins have a choice of their own.", theme = has, n = n),
        }
    }
}

/// "both skins that are on" and the like.
fn all_on(n: usize) -> String {
    match n {
        0 => say!("the skins that you switch on"),
        1 => say!("the skin that is on"),
        2 => say!("both skins that are on"),
        n => say!("all {n} skins that are on", n = n),
    }
}

/// Below the name of a theme. `on`: so many skins of the group are on, and `apart` of these have another choice.
fn about(t: &Found, chosen: bool, on: usize, apart: usize) -> String {
    match (t.mistakes, chosen, apart) {
        (0, true, 0) => say!("On all of them"),
        (0, true, n) if n >= on => say!("On none of them now"),
        (0, true, 1) => say!("On all but one"),
        (0, true, n) => say!("On all but {n}", n = n),
        (0, false, _) if t.three()[0].luminance() > 0.4 => say!("Light"),
        (0, false, _) => say!("Dark"),
        (n, ..) => count(n),
    }
}

/// All cards, group after group.
pub fn cards(f: &Facts) -> Vec<Record> {
    let packs = f.groups.packs.iter().map(|p| {
        let says = p.says(f.theme_name.as_deref());
        grouped(&p.name, &says, p.icon.as_deref(), pack_cards(f, p))
    });
    let mut out: Vec<Record> = packs.flatten().collect();
    let says = match f.groups.packs.len() {
        0 => say!("A click changes every skin that is on."),
        1 => say!("A click changes every skin that is on, also those of the pack above."),
        _ => say!("A click changes every skin that is on, also those of the packs above."),
    };
    out.extend(grouped(&all_skins(), &says, None, all_cards(f)));
    let single = f.groups.single.iter().map(single_card).collect();
    out.extend(grouped(&single_ones(), &say!("Click one to let it go with the others again."), None, single));
    out
}

/// Put them below this heading.
fn grouped(name: &str, says: &str, icon: Option<&Path>, mut cards: Vec<Record>) -> Vec<Record> {
    let n = cards.len();
    let icon = icon.map(|i| i.display().to_string()).unwrap_or_default();
    for c in &mut cards {
        c.insert("group".into(), text(name));
        c.insert("group_count".into(), Val::Num(n as f64));
        c.insert("group_says".into(), text(says));
        c.insert("group_icon".into(), text(&icon));
    }
    cards
}

fn back(skins: &str) -> String {
    say!("Give {skins} their own colours back", skins = skins)
}
fn lay(t: &Found, skins: &str, says: &str) -> String {
    say!("Lay {theme} over {skins}. {state}", theme = t.name, skins = skins, state = says)
}

/// The first gives every skin its own colours back.
fn all_cards(f: &Facts) -> Vec<Record> {
    // Without a theme for all, those that said they want their own have just that.
    let own = f.theme.is_none() && f.themed == 0;
    let mut first = card("", &say!("Each skin's own"), &say!("What its maker gave it"), own, None);
    first.insert("label".into(), text(back(&all_on(f.on.len()))));
    let mut out = vec![first];
    out.extend(f.themes.iter().map(|t| {
        let chosen = f.theme.is_some_and(|c| plain(c) == plain(&t.file));
        let says = about(t, chosen, f.on.len(), f.picked);
        let mut r = card(&t.file.display().to_string(), &t.name, &says, chosen, Some(t));
        r.insert("label".into(), text(lay(t, &all_on(f.on.len()), &says)));
        r
    }));
    out
}

fn pack_cards(f: &Facts, p: &Pack) -> Vec<Record> {
    let mut out = vec![];
    if let Some(name) = &f.theme_name {
        let all = f.themes.iter().find(|t| f.theme.is_some_and(|c| plain(c) == plain(&t.file)));
        let mut r = card("all", &say!("Same as all skins"), name, p.pick.is_none(), all);
        let label = say!("Let {skins} go with all skins, {theme}", skins = p.skins(), theme = name);
        r.insert("label".into(), text(label));
        out.push(r);
    }
    // Without a theme for all both are the same, and one that comes later may lie over it.
    let (id, own) = match &f.theme_name {
        Some(_) => (Pick::Own.text(), p.pick == Some(Pick::Own)),
        None => ("all".into(), !matches!(p.pick, Some(Pick::File(_)))),
    };
    let mut r = card(&id, &say!("The pack's own"), &say!("What its maker gave it"), own, None);
    r.insert("label".into(), text(back(&p.skins())));
    out.push(r);
    out.extend(p.themes.iter().map(|t| {
        let chosen = p.chosen().is_some_and(|c| c.file == t.file);
        let says = about(t, chosen, p.on, p.apart);
        let mut r = card(&t.file.display().to_string(), &t.name, &says, chosen, Some(t));
        r.insert("label".into(), text(lay(t, &p.skins(), &says)));
        r
    }));
    let folder = p.folder.display().to_string();
    for r in &mut out {
        r.insert("id".into(), text(format!("{folder}|{}", r["theme"].show())));
        r.insert("pack".into(), text(&folder));
    }
    out
}

fn single_card(s: &Single) -> Record {
    let has = s.theme.as_ref().map_or_else(|| say!("Its own colours"), |t| t.name.clone());
    let skin = s.skin.display().to_string();
    let mut r = card("all", &s.name, &has, false, s.theme.as_ref());
    r.insert("id".into(), text(format!("{skin}|")));
    r.insert("skin".into(), text(skin));
    let label = say!("{name} has {theme}. Let it go with the others again", name = s.name, theme = has);
    r.insert("label".into(), text(label));
    r
}

/// `theme`: what a click chooses, as [`Pick`] says it. "all" goes with the others, and nothing is each skin's own.
fn card(theme: &str, name: &str, says: &str, active: bool, look: Option<&Found>) -> Record {
    let mut r = Record::from([
        ("id".into(), text(theme)),
        ("theme".into(), text(theme)),
        ("pack".into(), text("")),
        ("skin".into(), text("")),
        ("name".into(), text(name)),
        ("says".into(), text(says)),
        ("active".into(), Val::Flag(active)),
        ("own".into(), Val::Flag(look.is_none())),
        ("broken".into(), Val::Flag(look.is_some_and(|t| t.mistakes > 0))),
    ]);
    r.extend(small(look));
    r
}

/// Its colours for a small picture of a panel, all solid. A name that it has not gets the nearest one that it has.
fn small(theme: Option<&Found>) -> Record {
    let Some(t) = theme else {
        return ["paper", "ink", "quiet", "raised", "accent"].map(|n| (n.into(), text("none"))).into();
    };
    let [paper, ink, accent] = t.three();
    let on_paper = |name: &str, or: f32| {
        let c = t.colors.get(name).copied().unwrap_or(Color { a: or, ..ink });
        text(paper.mix(Color { a: 1.0, ..c }, c.a).hex())
    };
    Record::from([
        ("paper".into(), text(paper.hex())),
        ("ink".into(), text(ink.hex())),
        ("quiet".into(), on_paper("quiet", 0.65)),
        ("raised".into(), on_paper("raised", 0.1)),
        ("accent".into(), text(accent.hex())),
    ])
}

/// What a click on a card changes, for `App::pick_themes`: each skin and pack with what is picked for it from now on. None: it was a
/// theme for all skins.
pub fn picks_of(card: &Record, on: &[PathBuf]) -> Option<Vec<(PathBuf, Option<Pick>)>> {
    let of = |n: &str| card.get(n).map(Val::show).filter(|s| !s.is_empty());
    if let Some(skin) = of("skin") {
        return Some(vec![(skin.into(), None)]);
    }
    let pack = PathBuf::from(of("pack")?);
    let theme = of("theme").filter(|t| t != "all").map(|t| Pick::parse(&t));
    let its = on.iter().filter(|s| pack_of(s).is_some_and(|p| plain(p) == plain(&pack)));
    let its: Vec<_> = its.map(|s| (s.clone(), None)).collect();
    Some([(pack, theme)].into_iter().chain(its).collect())
}

/// How many of these skins have another choice than the theme for all.
pub fn elsewhere(on: &[PathBuf], themes: &Themes) -> (usize, usize) {
    let picks: Vec<&Pick> = on.iter().filter_map(|s| themes.counts(s)).collect();
    (picks.len(), picks.iter().filter(|p| matches!(p, Pick::File(_))).count())
}

#[cfg(test)]
mod tests {
    use super::super::facts::tests::facts;
    use super::*;
    use reshell_skin::Theme;

    fn found(name: &str, mistakes: usize, colors: &str) -> Found {
        Found {
            file: format!("themes/{name}/theme.toml").into(),
            name: name.into(),
            mistakes,
            colors: Theme::parse(&format!("[colors]\n{colors}")).unwrap().colors,
        }
    }

    fn pack(pick: Option<Pick>, apart: usize) -> Pack {
        Pack {
            folder: "skins/neon".into(),
            name: "Neon".into(),
            icon: Some("skins/neon/icon.png".into()),
            themes: vec![found("Dusk", 0, "paper = '#000'"), found("Mint", 0, "paper = '#fff'")],
            pick,
            on: 3,
            apart,
        }
    }

    fn of(all: &[Record], n: &str) -> Vec<String> {
        all.iter().map(|r| r[n].show()).collect()
    }

    #[test]
    fn each_card_says_where_its_theme_is() {
        let all = [
            found("Moss", 0, "paper = '#15201af0'\nink = '#ecf4e8'"),
            found("Paper", 0, "paper = '#f6f4ef'\nink = '#20242c'"),
            found("Wrong", 2, "ink = '#fff'"),
        ];
        let on = ["a", "b", "c"].map(PathBuf::from);
        let mut f = Facts { on: &on, themes: &all, ..facts(&[], None) };
        let now = |f: &Facts, n: &str| of(&cards(f), n);
        assert_eq!(now(&f, "says")[1..], ["Dark", "Light", "2 mistakes"]);
        assert_eq!(now(&f, "active"), ["yes", "no", "no", "no"]);
        assert_eq!(now(&f, "own"), ["yes", "no", "no", "no"]);
        assert_eq!(now(&f, "broken")[3], "yes");
        assert_eq!(now(&f, "label")[1], "Lay Moss over all 3 skins that are on. Dark");
        assert_eq!(now(&f, "group"), ["All skins"; 4], "no group without anything in it");
        // One of them has a theme, so not every one has its own colours.
        (f.picked, f.themed) = (1, 1);
        assert_eq!(now(&f, "active"), ["no", "no", "no", "no"]);
        f.theme = Some(Path::new(r"Themes\moss\theme.toml"));
        assert_eq!((now(&f, "active")[1].as_str(), now(&f, "says")[1].as_str()), ("yes", "On all but one"));
        f.picked = 3;
        assert_eq!(now(&f, "says")[1], "On none of them now");
        (f.picked, f.themed) = (0, 0);
        assert_eq!((now(&f, "active")[0].as_str(), now(&f, "says")[1].as_str()), ("no", "On all of them"));
    }

    #[test]
    fn a_pack_has_its_themes_above_those_for_all() {
        let all = [found("Moss", 0, "paper = '#15201a'")];
        let mut groups = Groups { packs: vec![pack(None, 0)], single: vec![] };
        let show = |g: &Groups, theme: bool| {
            let mut f = Facts { themes: &all, groups: g, ..facts(&[], None) };
            if theme {
                (f.theme, f.theme_name) = (Some(all[0].file.as_path()), Some("Moss".into()));
            }
            cards(&f)
        };
        let active = |all: &[Record]| {
            let on = all.iter().filter(|r| r["active"].holds() && r["pack"].holds());
            on.map(|r| r["name"].show()).collect::<Vec<_>>()
        };
        let now = show(&groups, true);
        assert_eq!(of(&now, "name")[..4], ["Same as all skins", "The pack's own", "Dusk", "Mint"]);
        assert_eq!(of(&now, "group")[3..5], ["Neon", "All skins"]);
        assert_eq!(
            (active(&now), now[0]["group_says"].show()),
            (vec!["Same as all skins".into()], "Moss, like all skins".into())
        );
        assert_eq!(now[2]["label"].show(), "Lay Dusk over the 3 skins of Neon that are on. Dark");
        // Without a theme for all there is nothing to be the same as.
        let now = show(&groups, false);
        assert_eq!(
            (of(&now, "name")[0].as_str(), active(&now)),
            ("The pack's own", vec!["The pack's own".into()])
        );
        assert_eq!(now[0]["group_says"].show(), "The pack's own colours");
        let dusk = groups.packs[0].themes[0].file.clone();
        groups.packs = vec![pack(Some(Pick::File(dusk)), 1)];
        let now = show(&groups, true);
        assert_eq!((active(&now), now[2]["says"].show()), (vec!["Dusk".into()], "On all but one".into()));
        assert_eq!(now[0]["group_says"].show(), "Dusk. One of its skins has a choice of its own.");
        groups.packs = vec![pack(Some(Pick::Own), 0)];
        assert_eq!(active(&show(&groups, true)), ["The pack's own"]);
        // The same theme can be in two groups, and each card is one of its own.
        let ids = of(&show(&groups, true), "id");
        assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), ids.len());
    }

    #[test]
    fn a_click_means_the_group_that_the_card_is_in() {
        let on =
            ["skins/neon/a/skin.toml", "skins/dock/skin.toml", "Skins/Neon/b/skin.toml"].map(PathBuf::from);
        let one = Single {
            skin: on[1].clone(),
            name: "Dock".into(),
            theme: Some(found("Moss", 0, "ink = '#fff'")),
        };
        let groups = Groups { packs: vec![pack(None, 0)], single: vec![one] };
        let all = [found("Moss", 0, "ink = '#fff'")];
        let mut f = Facts { on: &on, themes: &all, groups: &groups, ..facts(&[], None) };
        (f.theme, f.theme_name) = (Some(all[0].file.as_path()), Some("Moss".into()));
        let cards = cards(&f);
        let click = |i: usize| picks_of(&cards[i], &on);
        let neon = |pick: Option<Pick>| {
            Some(vec![("skins/neon".into(), pick), (on[0].clone(), None), (on[2].clone(), None)])
        };
        assert_eq!(click(0), neon(None));
        assert_eq!(click(1), neon(Some(Pick::Own)));
        assert_eq!(click(2), neon(Some(Pick::File("themes/Dusk/theme.toml".into()))));
        assert_eq!((click(4), click(5)), (None, None), "those are for all skins");
        assert_eq!(cards[6]["label"].show(), "Dock has Moss. Let it go with the others again");
        assert_eq!(click(6), Some(vec![(on[1].clone(), None)]));
    }

    #[test]
    fn packs_are_found_by_the_skins_that_are_on() {
        let top = std::env::temp_dir().join(format!("reshell-theme-groups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let skin = |at: &str, group: Group| {
            let file = top.join("skins").join(at).join("skin.toml");
            shelf::Found {
                file,
                group,
                folder: at.into(),
                name: at.into(),
                about: String::new(),
                kind: None,
                mistakes: 0,
                tile: None,
                picture: None,
                icon: None,
            }
        };
        let neon = || Group::Pack("Neon".into());
        let all = [
            skin("neon/a", neon()),
            skin("neon/b", neon()),
            skin("neon-2/a", neon()),
            skin("plain/a", Group::Pack("Plain".into())),
            skin("dock", Group::Default),
        ];
        for at in ["skins/neon/themes/dusk", "skins/neon-2/themes/dusk"] {
            std::fs::create_dir_all(top.join(at)).unwrap();
            std::fs::write(top.join(at).join(theme::FILE), "[colors]\nink = '#fff'").unwrap();
        }
        let on = all.each_ref().map(|s| s.file.clone());
        let mut themes = Themes::default();
        themes.set_pick(&on[1], Some(Pick::Own));
        let got = Groups::of(&all, &on, &themes);
        let brief: Vec<_> =
            got.packs.iter().map(|p| (p.name.as_str(), p.on, p.apart, p.themes.len())).collect();
        assert_eq!(brief, [("Neon (neon)", 2, 1, 1), ("Neon (neon-2)", 1, 0, 1)], "Plain brings none");
        assert_eq!(got.single.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["neon/b"]);
        assert_eq!(elsewhere(&on, &themes), (1, 0));
        // Only what is on counts, and a choice that is gone can still be taken back.
        themes.set_pick(&top.join("skins/plain"), Some(Pick::File(top.join("gone/theme.toml"))));
        let got = Groups::of(&all, &on[3..4], &themes);
        assert_eq!((got.packs.len(), got.packs[0].themes[0].mistakes, got.single.len()), (1, 1, 0));
        assert_eq!(elsewhere(&on, &themes), (2, 1));
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn the_small_picture_is_solid_and_whole() {
        let t = found("Few", 0, "paper = '#00000080'\nink = '#ffffff'\nraised = '#ffffff80'");
        let r = small(Some(&t));
        assert_eq!((r["paper"].show(), r["accent"].show()), ("#000000".into(), "#ffffff".into()));
        assert_eq!(r["raised"].show(), "#808080", "mixed with the ground, as on the screen");
        assert_eq!(r["quiet"].show(), "#a6a6a6", "made from the ink");
        assert_eq!(small(None).len(), r.len());
    }
}
