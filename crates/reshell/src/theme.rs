//! The themes in use. One can lie over all skins that are on, each pack can have another in place of that, and each skin one of
//! its own: from its own folder `themes`, from that of its pack, or one of those for all. The skins are read as before, and
//! `LiveSkin` puts the colours in.
//!
//! - What a person picks for one skin counts for more than what they pick for its pack, and that for more than the theme for all.
//! - Both picks are kept in one list: that of a skin under its file, that of a pack under its folder.
//! - Of each file the last version that worked stays, and what is wrong with it is told.
//! - Only the theme for all may bring a wallpaper. Skins cannot quarrel about it.
//! - The skin in the editor shows its own colours, because those are what the editor changes.
//! - The control panel goes with what most skins that are on have, but only as far as it can be read in it: `own/dress.rs`.
use crate::app::App;
use crate::args;
use crate::notice::{Message, Notice};
use crate::own::packs::pack_of;
use crate::watch::{self, Watch, plain};
use reshell_skin::{Color, Colors, Problems, Read, Rect, Theme};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use toml::de::DeTable;
use windows::core::Result as Done;

pub const FILE: &str = "theme.toml";
/// More than anybody can look through.
pub const MOST: usize = 60;

/// What the person has picked for one skin, or for a pack. Without a pick it goes with its pack, or with the theme for all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The colours of its own file, whatever lies over the others.
    Own,
    /// This theme.
    File(PathBuf),
}

/// Skins by their files and packs by their folders, with what was picked for each.
pub type Picks = Vec<(PathBuf, Pick)>;

impl Pick {
    /// How the files of Reshell say it. No theme is called that, because each is a path to a `theme.toml`.
    const OWN: &str = "none";

    pub fn parse(text: &str) -> Pick {
        if text == Pick::OWN { Pick::Own } else { Pick::File(text.into()) }
    }
    pub fn text(&self) -> String {
        match self {
            Pick::Own => Pick::OWN.into(),
            Pick::File(f) => f.display().to_string(),
        }
    }
    fn same(&self, other: &Pick) -> bool {
        match (self, other) {
            (Pick::File(a), Pick::File(b)) => plain(a) == plain(b),
            _ => self == other,
        }
    }
}

pub fn pick_of<'a>(picks: &'a Picks, skin: &Path) -> Option<&'a Pick> {
    picks.iter().find(|p| plain(&p.0) == plain(skin)).map(|p| &p.1)
}

/// These skins, and the packs that they are in: everything that can have a pick which counts for one of them.
pub fn with_packs(skins: &[PathBuf]) -> Vec<PathBuf> {
    let mut been = HashSet::new();
    let packs = skins.iter().filter_map(|s| pack_of(s)).filter(|p| been.insert(plain(p)));
    let packs: Vec<PathBuf> = packs.map(Path::to_path_buf).collect();
    skins.iter().cloned().chain(packs).collect()
}

/// What counts for this skin: its own pick, or else that of its pack.
fn counts<'a>(picks: &'a Picks, skin: &Path) -> Option<&'a Pick> {
    pick_of(picks, skin).or_else(|| pick_of(picks, pack_of(skin)?))
}

/// Picks as the files of Reshell have them, and whether all of them make sense.
pub fn picks_in(t: &DeTable) -> (Picks, bool) {
    let all = t.iter().filter_map(|(skin, pick)| {
        Some((PathBuf::from(&**skin.get_ref()), Pick::parse(pick.get_ref().as_str()?)))
    });
    let all: Picks = all.collect();
    let whole = all.len() == t.len();
    (all, whole)
}

/// The same skins with the same picks. Their order makes no difference.
pub fn same_picks(a: &Picks, b: &Picks) -> bool {
    let is = |p: &(PathBuf, Pick)| pick_of(b, &p.0).is_some_and(|o| o.same(&p.1));
    a.len() == b.len() && a.iter().all(is)
}

/// The file of a theme that is in use. It is read again after each change.
pub struct Followed {
    pub file: PathBuf,
    _watch: Option<Watch>,
    /// The last version that worked.
    good: Option<Theme>,
    pub problems: Option<Problems>,
}

#[derive(Default)]
pub struct Themes {
    /// The one that lies over all skins.
    pub all: Option<Followed>,
    /// What was picked for single skins and for packs, also for those that are off.
    pub picks: Picks,
    /// The files of these picks, as far as their skins are there.
    single: Vec<Followed>,
    pub notice: Option<Notice>,
    /// The message may have to be another one.
    pub untold: bool,
}

/// One that can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub file: PathBuf,
    /// What it calls itself, or else its folder.
    pub name: String,
    pub mistakes: usize,
    pub colors: Colors,
}

pub fn folder_of(file: &Path) -> String {
    file.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into()).unwrap_or_default()
}

/// What to call it.
fn called(file: &Path, name: &str) -> String {
    if name.is_empty() { folder_of(file) } else { name.into() }
}

impl Followed {
    /// Read the file now, so that no skin shows up in other colours first, and again after each change.
    pub fn new(file: PathBuf) -> Followed {
        let first = watch::read(&file);
        let watch = watch::start(file.clone());
        if let Err(e) = &watch {
            eprintln!("Changes to {} will not be noticed: {e}", file.display());
        }
        let mut out = Followed { file, _watch: watch.ok(), good: None, problems: None };
        out.offer(&first);
        out
    }

    /// A version with a mistake changes nothing except what is said about it. True: that is something else now.
    fn offer(&mut self, read: &Read) -> bool {
        let before = self.problems.take();
        match Theme::read(read) {
            Ok(t) => self.good = Some(t),
            Err(p) => self.problems = Some(p),
        }
        self.problems != before
    }

    pub fn colors(&self) -> Colors {
        self.good.as_ref().map(|t| t.colors.clone()).unwrap_or_default()
    }

    /// `None` when no version of it ever worked.
    fn name(&self) -> Option<String> {
        Some(called(&self.file, &self.good.as_ref()?.name))
    }

    fn message(&self, without: &str) -> Option<Message> {
        let p = self.problems.as_ref()?;
        let instead = if self.good.is_some() { "Its last good version stays." } else { without };
        Some(Message::refused(&format!("{}/{FILE}", folder_of(&self.file)), p, instead))
    }

    /// For a choice that was just made: one with a mistake is not taken.
    fn sound(self) -> Result<Followed, String> {
        match &self.problems {
            Some(p) => Err(format!("{}\n\n{p}\n\nThe colours stay as they are.", self.file.display())),
            None => Ok(self),
        }
    }
}

impl Themes {
    pub fn new(all: Option<PathBuf>, picks: Picks) -> Themes {
        Themes { all: all.map(Followed::new), picks, untold: true, ..Themes::default() }
    }

    /// The file of the one for all.
    pub fn chosen(&self) -> Option<&PathBuf> {
        self.all.as_ref().map(|t| &t.file)
    }

    /// Its colours. None without one.
    pub fn colors(&self) -> Colors {
        self.all.as_ref().map(Followed::colors).unwrap_or_default()
    }

    /// The picture that it brings for the desktop.
    pub fn wallpaper(&self) -> Option<PathBuf> {
        let all = self.all.as_ref()?;
        let name = all.good.as_ref()?.wallpaper.as_ref()?;
        std::path::absolute(all.file.parent()?.join(name)).ok()
    }

    /// The name of the one that lies over the skins now.
    pub fn name(&self) -> Option<String> {
        self.all.as_ref()?.name()
    }

    /// What was picked for just this skin, or for just this pack.
    pub fn pick(&self, of: &Path) -> Option<&Pick> {
        pick_of(&self.picks, of)
    }

    /// The pick that this skin goes by, which may be that of its pack. None: it goes with the theme for all.
    pub fn counts(&self, skin: &Path) -> Option<&Pick> {
        counts(&self.picks, skin)
    }

    /// Only what is remembered. [`App::lay_theme`] brings it to the screens.
    pub fn set_pick(&mut self, skin: &Path, pick: Option<Pick>) {
        self.picks.retain(|p| plain(&p.0) != plain(skin));
        self.picks.extend(pick.map(|p| (skin.to_path_buf(), p)));
    }

    /// The theme that this skin has, if any.
    pub fn of(&self, skin: &Path) -> Option<&Followed> {
        match self.counts(skin) {
            None => self.all.as_ref(),
            Some(Pick::Own) => None,
            Some(Pick::File(f)) => self.single.iter().find(|t| plain(&t.file) == plain(f)),
        }
    }

    /// What that one is called.
    pub fn name_of(&self, skin: &Path) -> Option<String> {
        self.of(skin)?.name()
    }

    /// The colours that belong over this skin. The file of its theme is followed from now on.
    pub fn colors_for(&mut self, skin: &Path) -> Colors {
        if let (Some(Pick::File(f)), None) = (self.counts(skin).cloned(), self.of(skin)) {
            self.single.push(Followed::new(f));
            self.untold = true;
        }
        self.of(skin).map(Followed::colors).unwrap_or_default()
    }

    /// Let go of the files that none of these skins has any more.
    fn keep(&mut self, skins: &[PathBuf]) {
        let picks = skins.iter().filter_map(|s| counts(&self.picks, s));
        let used: HashSet<String> =
            picks.filter_map(|p| if let Pick::File(f) = p { Some(plain(f)) } else { None }).collect();
        let before = self.single.len();
        self.single.retain(|t| used.contains(&plain(&t.file)));
        self.untold |= self.single.len() != before;
    }

    /// Whether this is the file of a theme in use.
    pub fn follows(&self, file: &Path) -> bool {
        self.all.iter().chain(&self.single).any(|t| t.file == file)
    }

    fn message(&self) -> Option<Message> {
        let all = self.all.iter().find_map(|t| t.message("Each skin has its own colours."));
        all.or_else(|| self.single.iter().find_map(|t| t.message("The skin has its own colours.")))
    }
}

/// The folders with themes that belong to this skin: beside its file, and beside the skins of its pack.
pub fn places_of(skin: &Path) -> Vec<PathBuf> {
    [skin.parent(), pack_of(skin)].into_iter().flatten().map(|p| p.join("themes")).collect()
}

/// What a copy of a skin gets picked. A theme that was copied with it counts, not the one in the folder of the first.
pub fn copied(pick: Option<&Pick>, from: &Path, to: &Path) -> Option<Pick> {
    let Pick::File(f) = pick? else { return pick.cloned() };
    let folder = f.parent()?;
    let its = folder.parent().is_some_and(|p| places_of(from).iter().any(|o| plain(o) == plain(p)));
    let new = to.parent()?.join("themes").join(folder.file_name()?).join(FILE);
    Some(Pick::File(if its && new.is_file() { new } else { f.clone() }))
}

/// The files of the themes in one such folder.
pub fn files_in(place: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(place).into_iter().flatten().flatten().take(MOST);
    all.map(|e| e.path().join(FILE)).filter(|f| f.is_file()).collect()
}

/// The themes in one such folder, by name.
pub fn list_in(place: &Path) -> Vec<Found> {
    let mut found: Vec<Found> = files_in(place).into_iter().map(look).collect();
    found.sort_by_cached_key(|f| (f.name.to_lowercase(), plain(&f.file)));
    found
}

/// Those that belong to this skin, by name. Its own come before those of its pack.
pub fn list_of(skin: &Path) -> Vec<Found> {
    places_of(skin).iter().flat_map(|p| list_in(p)).take(MOST).collect()
}

/// The folder for a new theme for all skins: beside the skins that are near the program, or else beside the first of
/// these folders with skins. [`list`] looks into both. It need not be there yet.
pub fn folder_for_all(skins: &[PathBuf]) -> Result<PathBuf, String> {
    let all = args::places().into_iter().take(1).chain(skins.iter().cloned());
    let mut beside = all.filter_map(|p| Some(p.parent()?.join("themes")));
    beside.next().ok_or("There is no folder with skins, and themes belong beside it.".into())
}

/// All in the folders called `themes` beside these folders with skins, and beside the chosen one.
pub fn list(skins: &[PathBuf], chosen: Option<&Path>) -> Vec<Found> {
    let near = args::places().into_iter().take(1);
    let beside = skins.iter().cloned().chain(near).filter_map(|p| Some(p.parent()?.join("themes")));
    let its = chosen.and_then(|c| c.parent()?.parent()).map(Path::to_path_buf);
    let (mut been, mut out) = (HashSet::new(), vec![]);
    // The chosen one under the name by which it is chosen, and always there.
    let mut files: Vec<PathBuf> = chosen.map(Path::to_path_buf).into_iter().collect();
    for place in its.into_iter().chain(beside) {
        files.extend(files_in(&place));
    }
    for file in files {
        if out.len() < MOST && been.insert(plain(&file)) {
            out.push(look(file));
        }
    }
    out.sort_by_cached_key(|f| (f.name.to_lowercase(), plain(&f.file)));
    out
}

pub fn look(file: PathBuf) -> Found {
    let read = Theme::read(&watch::read(&file));
    let mistakes = read.as_ref().err().map_or(0, |p| p.0.len());
    let theme = read.unwrap_or_default();
    Found { name: called(&file, &theme.name), mistakes, colors: theme.colors, file }
}

/// Those of a theme that is not chosen.
pub fn colors_of(file: &Path) -> Result<Colors, String> {
    Theme::read(&watch::read(file)).map(|t| t.colors).map_err(|p| format!("{}\n{p}", file.display()))
}

impl Found {
    /// Its colours for paper, ink and accent, as far as it has them. All solid, to be seen on any ground.
    pub fn three(&self) -> [Color; 3] {
        let one = |n: &str| self.colors.get(n).map(|c| Color { a: 1.0, ..*c });
        let ink = one("ink").unwrap_or(Color::WHITE);
        [one("paper").unwrap_or(reshell_skin::PAPER), ink, one("accent").unwrap_or(ink)]
    }
}

impl App {
    /// Lay this theme over all skins that are on, or none, and remember that. One with a mistake is not taken. Skins
    /// with a pick of their own keep that.
    pub fn choose_theme(&mut self, file: Option<PathBuf>) -> Result<(), String> {
        let sound = self.themes.all.as_ref().is_none_or(|t| t.problems.is_none());
        if file.as_ref() == self.themes.chosen() && sound {
            return Ok(());
        }
        let new = file.map(Followed::new).map(Followed::sound).transpose()?;
        let mut settings = self.takeover.settings()?;
        settings.theme = new.as_ref().map(|t| t.file.clone());
        (self.themes.all, self.themes.untold) = (new, true);
        self.lay_theme();
        self.takeover.write(&settings)
    }

    /// The same for single skins and packs. `None`: it goes with the others again. All of them, or none when a theme has a mistake.
    pub fn pick_themes(&mut self, picks: &[(PathBuf, Option<Pick>)]) -> Result<(), String> {
        let new = |p: &&(PathBuf, Option<Pick>)| self.themes.pick(&p.0) != p.1.as_ref();
        let new: Vec<_> = picks.iter().filter(new).cloned().collect();
        let mut files: Vec<&PathBuf> =
            new.iter().filter_map(|p| if let Some(Pick::File(f)) = &p.1 { Some(f) } else { None }).collect();
        files.dedup();
        files.into_iter().try_for_each(|f| Followed::new(f.clone()).sound().map(|_| ()))?;
        self.set_picks(&new)
    }

    /// Without a look at the themes, for picks that were there before.
    pub fn set_picks(&mut self, picks: &[(PathBuf, Option<Pick>)]) -> Result<(), String> {
        if picks.iter().all(|p| self.themes.pick(&p.0) == p.1.as_ref()) {
            return Ok(());
        }
        picks.iter().for_each(|(of, pick)| self.themes.set_pick(of, pick.clone()));
        self.lay_theme();
        self.remember_picks()
    }

    pub fn remember_picks(&self) -> Result<(), String> {
        let mut settings = self.takeover.settings()?;
        settings.skin_themes = self.themes.picks.clone();
        self.takeover.write(&settings)
    }

    /// The file of a theme in use was read.
    pub fn theme_read(&mut self, file: &Path, read: &Read) {
        for t in self.themes.all.iter_mut().chain(&mut self.themes.single).filter(|t| t.file == file) {
            if t.offer(read) {
                if let Some(p) = &t.problems {
                    eprintln!("The theme was not applied:\n{p}");
                }
                self.themes.untold = true;
            }
        }
        self.lay_theme();
    }

    /// Give every skin the colours that belong to it now. What is going on in a skin goes on, and each part moves to
    /// its new colour as it moves to any other.
    pub fn lay_theme(&mut self) {
        let skins: Vec<PathBuf> = self.skins().map(|d| d.file.clone()).collect();
        self.themes.keep(&skins);
        let colors: Vec<Colors> = skins.iter().map(|s| self.themes.colors_for(s)).collect();
        // Only the chosen skin can be in the editor.
        let (edited, none) = (self.editor.is_some().then_some(self.desk.number), Colors::new());
        for (d, its) in self.desks_mut().filter(|d| !d.own).zip(&colors) {
            let its = if edited == Some(d.number) { &none } else { its };
            d.changed |= d.live.set_theme(its);
        }
        self.dress_panel();
        self.follow_wallpaper();
        self.news_for_panel = true;
    }

    /// Show, change or take away the message about the theme. It has a place of its own on the main screen.
    pub fn tell_theme(&mut self) -> Done<()> {
        if !std::mem::take(&mut self.themes.untold) {
            return Ok(());
        }
        self.themes.notice = None;
        let main = self.screens.iter().find(|s| s.primary).or(self.screens.first()).copied();
        let (Some(message), Some(screen)) = (self.themes.message(), main) else { return Ok(()) };
        self.use_font("");
        let others: Vec<Rect> =
            self.desks().filter_map(|d| d.notice.as_ref()).map(|n| n.1.place(&screen)).collect();
        self.themes.notice = Some(Notice::show(&self.gfx, &message, &screen, None, &others)?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(s: &str) -> Read {
        Ok(s.as_bytes().to_vec())
    }

    fn followed(file: &str) -> Followed {
        Followed { file: file.into(), _watch: None, good: None, problems: None }
    }

    #[test]
    fn a_broken_theme_changes_only_what_is_said() {
        let mut t = Themes { all: Some(followed("themes/mine/theme.toml")), ..Themes::default() };
        let offer = |t: &mut Themes, read: &Read| t.all.as_mut().unwrap().offer(read);
        assert!(offer(&mut t, &bytes("[colors]\nink = '#12'")));
        assert!(t.colors_for(Path::new("a")).is_empty() && t.name().is_none());
        assert!(t.message().unwrap().text().contains("Each skin has its own colours"));
        assert!(offer(&mut t, &bytes("[colors]\nink = '#123456'")));
        let good = t.colors_for(Path::new("a"));
        assert_eq!((good.len(), t.name().as_deref(), t.message()), (1, Some("mine"), None));
        for broken in [bytes("[colors]\nink = 3"), bytes(""), Err("gone".into())] {
            offer(&mut t, &broken);
            let said = t.message().unwrap().text();
            assert!(
                said.starts_with("mine/theme.toml was not applied. Its last good version stays"),
                "{said}"
            );
            assert_eq!(t.colors_for(Path::new("a")), good);
        }
        offer(&mut t, &bytes("name = 'Mine'\n[colors]\nink = '#123456'"));
        assert_eq!((t.name().as_deref(), t.message()), (Some("Mine"), None));
        assert_eq!((Themes::default().name(), t.wallpaper()), (None, None));
        offer(&mut t, &bytes("wallpaper = 'a.jpg'\n[colors]\nink = '#123456'"));
        assert!(t.wallpaper().is_some_and(|w| w.is_absolute() && w.ends_with("themes/mine/a.jpg")));
    }

    #[test]
    fn a_pick_for_one_skin_counts_for_more_than_the_theme_for_all() {
        let (mut all, mut one) =
            (followed("themes/all/theme.toml"), followed("skins/a/themes/one/theme.toml"));
        all.offer(&bytes("name = 'All'\n[colors]\nink = '#111111'"));
        one.offer(&bytes("name = 'One'\n[colors]\nink = '#222222'"));
        let mut t = Themes { all: Some(all), single: vec![one], ..Themes::default() };
        let (a, b) = (Path::new("skins/a/skin.toml"), Path::new("skins/b/skin.toml"));
        let ink = |t: &mut Themes, skin| t.colors_for(skin).get("ink").map(|c| c.hex());
        assert_eq!(ink(&mut t, a).as_deref(), Some("#111111"));
        // However the path is written.
        t.set_pick(
            Path::new(r"Skins\A\skin.toml"),
            Some(Pick::File(r"skins\a\themes\ONE\theme.toml".into())),
        );
        assert_eq!((ink(&mut t, a).as_deref(), t.name_of(a).as_deref()), (Some("#222222"), Some("One")));
        assert_eq!((ink(&mut t, b).as_deref(), t.name_of(b).as_deref()), (Some("#111111"), Some("All")));
        // Without the theme for all it stays.
        t.all = None;
        assert_eq!((ink(&mut t, a).as_deref(), ink(&mut t, b)), (Some("#222222"), None));
        t.set_pick(b, Some(Pick::Own));
        t.keep(&[b.into()]);
        assert!(t.single.is_empty() && t.untold, "nobody has it any more");
        assert_eq!((t.picks.len(), t.name_of(b)), (2, None), "but it is remembered for the skin that is off");
        t.set_pick(a, None);
        assert_eq!(t.picks, [(b.into(), Pick::Own)]);
        // One that is gone says so, and the skin has its own colours.
        t.set_pick(a, Some(Pick::File("no such/theme.toml".into())));
        assert!(ink(&mut t, a).is_none());
        assert!(t.message().unwrap().text().contains("The skin has its own colours"));
    }

    #[test]
    fn a_pack_counts_for_more_than_all_and_a_skin_for_more_than_its_pack() {
        let (mut all, mut pack) =
            (followed("themes/all/theme.toml"), followed("skins/neon/themes/dusk/theme.toml"));
        all.offer(&bytes("name = 'All'\n[colors]\nink = '#111111'"));
        pack.offer(&bytes("name = 'Dusk'\n[colors]\nink = '#222222'"));
        let dusk = Pick::File(pack.file.clone());
        let mut t = Themes { all: Some(all), single: vec![pack], ..Themes::default() };
        let skins =
            ["skins/neon/a/skin.toml", "skins/neon/b/skin.toml", "skins/c/skin.toml"].map(PathBuf::from);
        let names = |t: &Themes| skins.each_ref().map(|s| t.name_of(s).unwrap_or_default());
        assert_eq!(names(&t), ["All", "All", "All"]);
        let folder = Path::new("skins/neon");
        t.set_pick(folder, Some(dusk));
        assert_eq!(names(&t), ["Dusk", "Dusk", "All"]);
        assert!(t.pick(&skins[0]).is_none() && t.counts(&skins[0]).is_some());
        t.set_pick(&skins[1], Some(Pick::Own));
        assert_eq!(names(&t), ["Dusk", "", "All"]);
        t.keep(&skins);
        assert_eq!(t.single.len(), 1, "it is in use as long as a skin of the pack is on");
        t.keep(&skins[1..]);
        assert!(t.single.is_empty());
        let all = with_packs(&skins);
        assert_eq!(all[..3], skins);
        assert_eq!(all[3..], [folder], "each pack once, and a skin without one has none");
    }

    #[test]
    fn picks_are_the_same_in_any_order() {
        let of = |all: &[(&str, &str)]| all.iter().map(|p| (p.0.into(), Pick::parse(p.1))).collect::<Picks>();
        let a = of(&[("a", "none"), ("b", "x/theme.toml")]);
        assert!(same_picks(&a, &of(&[("B", r"X\theme.toml"), ("a", "none")])));
        assert!(
            !same_picks(&a, &of(&[("a", "none")])) && !same_picks(&a, &of(&[("a", "none"), ("b", "none")]))
        );
        assert_eq!(
            a.iter().map(|p| Pick::parse(&p.1.text())).collect::<Vec<_>>(),
            [a[0].1.clone(), a[1].1.clone()]
        );
    }

    #[test]
    fn a_skin_and_its_pack_bring_themes() {
        let top = std::env::temp_dir().join(format!("reshell-skin-themes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        for (place, name) in [
            ("skins/neon/clock/themes/b", "Rose"),
            ("skins/neon/themes/a", "Dusk"),
            ("skins/neon/clock/themes/c", "Mint"),
            ("themes/x", "All"),
        ] {
            std::fs::create_dir_all(top.join(place)).unwrap();
            std::fs::write(top.join(place).join(FILE), format!("name = '{name}'\n[colors]\nink = '#fff'"))
                .unwrap();
        }
        let of = |skin: &str| list_of(&top.join(skin)).into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(of("skins/neon/clock/skin.toml"), ["Mint", "Rose", "Dusk"]);
        assert_eq!(of("skins/neon/dock/skin.toml"), ["Dusk"]);
        assert!(of("skins/alone/skin.toml").is_empty(), "those for all are not its own");
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn themes_are_found_beside_the_skins() {
        let top = std::env::temp_dir().join(format!("reshell-themes-{}", std::process::id()));
        let theme = |place: &str, text: &str| {
            let f = top.join(place).join(FILE);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, text).unwrap();
            f
        };
        let b = theme("a/themes/b", "name = 'Zebra'\n[colors]\npaper = '#ffffff88'\naccent = '#f00'");
        theme("a/themes/C", "[colors]\nink = 1");
        let far = theme("far/themes/one", "name = 'One'\n[colors]\nink = '#000'");
        std::fs::create_dir_all(top.join("a/themes/empty")).unwrap();
        let place = [top.join("a/skins"), top.join("A/skins")];
        let of = |chosen| {
            let all = list(&place, chosen);
            all.into_iter().filter(|f| f.file.starts_with(&top) || f.file == b).collect::<Vec<_>>()
        };
        let brief: Vec<_> = of(None).into_iter().map(|f| (f.name, f.mistakes)).collect();
        assert_eq!(brief, [("C".into(), 1), ("Zebra".into(), 0)]);
        // The chosen one is there wherever it is, with those beside it, and only once.
        assert!(of(Some(&far)).iter().any(|f| f.file == far));
        assert_eq!(of(Some(&b)).len(), 2);
        let [paper, ink, accent] = of(None)[1].three();
        assert_eq!((paper, ink), (Color::WHITE, Color::WHITE));
        assert_eq!(accent, Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 });
        // A new one goes where the list finds it.
        let new = folder_for_all(&place).unwrap();
        assert!(new.ends_with("themes"));
        assert!(args::places().first().is_none_or(|p| p.parent() == new.parent()));
        // One that is gone is still in the list, because it is chosen.
        let gone = top.join("a/themes/gone").join(FILE);
        assert_eq!(of(Some(&gone)).iter().filter(|f| f.mistakes == 1).count(), 2);
        std::fs::remove_dir_all(top).unwrap();
    }
}
