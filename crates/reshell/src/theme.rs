//! The theme that lies over the skins that are on: which one the person has chosen, the last version of it that
//! worked, and what is wrong with the file. The skins are read as before, and `LiveSkin` puts the colours in.
//!
//! The skin in the editor shows its own colours, because those are what the editor changes. The control panel is no
//! skin that somebody chose, so it keeps its own as well.
use crate::app::App;
use crate::args;
use crate::notice::{Message, Notice};
use crate::watch::{self, Watch, plain};
use reshell_skin::{Color, Colors, Problems, Read, Rect, Theme};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use windows::core::Result as Done;

const FILE: &str = "theme.toml";
/// More than anybody can look through.
const MOST: usize = 60;

#[derive(Default)]
pub struct Themes {
    /// The file that the person has chosen.
    pub chosen: Option<PathBuf>,
    watch: Option<Watch>,
    /// The last version that worked.
    good: Option<Theme>,
    pub problems: Option<Problems>,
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

impl Themes {
    /// Read the file now, so that no skin shows up in other colours first, and again after each change.
    pub fn of(chosen: Option<PathBuf>) -> Themes {
        let mut out = Themes { chosen, untold: true, ..Themes::default() };
        if let Some(file) = &out.chosen {
            let first = watch::read(file);
            match watch::start(file.clone()) {
                Ok(w) => out.watch = Some(w),
                Err(e) => eprintln!("Changes to {} will not be noticed: {e}", file.display()),
            }
            out.offer(&first);
        }
        out
    }

    /// A version with a mistake changes nothing except what is said about it.
    fn offer(&mut self, read: &Read) {
        match Theme::read(read) {
            Ok(t) => (self.good, self.problems) = (Some(t), None),
            Err(p) => self.problems = Some(p),
        }
    }

    pub fn colors(&self) -> Colors {
        self.good.as_ref().map(|t| t.colors.clone()).unwrap_or_default()
    }

    /// The picture that it brings for the desktop.
    pub fn wallpaper(&self) -> Option<PathBuf> {
        let name = self.good.as_ref()?.wallpaper.as_ref()?;
        std::path::absolute(self.chosen.as_ref()?.parent()?.join(name)).ok()
    }

    /// The name of the one that lies over the skins now.
    pub fn name(&self) -> Option<String> {
        Some(called(self.chosen.as_ref()?, &self.good.as_ref()?.name))
    }

    fn message(&self) -> Option<Message> {
        let (file, p) = (self.chosen.as_ref()?, self.problems.as_ref()?);
        let instead = match self.good {
            Some(_) => "Its last good version stays.",
            None => "Each skin has its own colours.",
        };
        Some(Message::refused(&format!("{}/{FILE}", folder_of(file)), p, instead))
    }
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
        let all = std::fs::read_dir(place).into_iter().flatten().flatten().take(MOST);
        files.extend(all.map(|e| e.path().join(FILE)).filter(|f| f.is_file()));
    }
    for file in files {
        if out.len() < MOST && been.insert(plain(&file)) {
            out.push(look(file));
        }
    }
    out.sort_by_cached_key(|f| (f.name.to_lowercase(), plain(&f.file)));
    out
}

fn look(file: PathBuf) -> Found {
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
    /// Lay this theme over all skins that are on, or none, and remember that. One with a mistake is not taken.
    pub fn choose_theme(&mut self, file: Option<PathBuf>) -> Result<(), String> {
        if file == self.themes.chosen && self.themes.problems.is_none() {
            return Ok(());
        }
        let new = Themes::of(file);
        if let (Some(file), Some(p)) = (&new.chosen, &new.problems) {
            return Err(format!("{}\n\n{p}\n\nThe colours stay as they are.", file.display()));
        }
        let mut settings = self.takeover.settings()?;
        settings.theme = new.chosen.clone();
        self.themes = new;
        self.lay_theme();
        self.takeover.write(&settings)
    }

    /// The file of the chosen theme was read.
    pub fn theme_read(&mut self, read: &Read) {
        let before = self.themes.problems.clone();
        self.themes.offer(read);
        if self.themes.problems != before {
            if let Some(p) = &self.themes.problems {
                eprintln!("The theme was not applied:\n{p}");
            }
            self.themes.untold = true;
        }
        self.lay_theme();
    }

    /// Give every skin the colours that belong to it now. What is going on in a skin goes on, and each part moves to
    /// its new colour as it moves to any other.
    pub fn lay_theme(&mut self) {
        let (colors, none) = (self.themes.colors(), Colors::new());
        // Only the chosen skin can be in the editor.
        let edited = self.editor.is_some().then_some(self.desk.number);
        for d in self.desks_mut().filter(|d| !d.own) {
            let its = if edited == Some(d.number) { &none } else { &colors };
            d.changed |= d.live.set_theme(its);
        }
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

    #[test]
    fn a_broken_theme_changes_only_what_is_said() {
        let mut t = Themes { chosen: Some("themes/mine/theme.toml".into()), ..Themes::default() };
        t.offer(&bytes("[colors]\nink = '#12'"));
        assert!(t.colors().is_empty() && t.name().is_none());
        assert!(t.message().unwrap().text().contains("Each skin has its own colours"));
        t.offer(&bytes("[colors]\nink = '#123456'"));
        assert_eq!((t.colors().len(), t.name().as_deref(), t.message()), (1, Some("mine"), None));
        let good = t.colors();
        for broken in [bytes("[colors]\nink = 3"), bytes(""), Err("gone".into())] {
            t.offer(&broken);
            let said = t.message().unwrap().text();
            assert!(
                said.starts_with("mine/theme.toml was not applied. Its last good version stays"),
                "{said}"
            );
            assert_eq!(t.colors(), good);
        }
        t.offer(&bytes("name = 'Mine'\n[colors]\nink = '#123456'"));
        assert_eq!((t.name().as_deref(), t.message()), (Some("Mine"), None));
        assert_eq!((Themes::default().name(), t.wallpaper()), (None, None));
        t.offer(&bytes("wallpaper = 'a.jpg'\n[colors]\nink = '#123456'"));
        assert!(t.wallpaper().is_some_and(|w| w.is_absolute() && w.ends_with("themes/mine/a.jpg")));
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
        // One that is gone is still in the list, because it is chosen.
        let gone = top.join("a/themes/gone").join(FILE);
        assert_eq!(of(Some(&gone)).iter().filter(|f| f.mistakes == 1).count(), 2);
        std::fs::remove_dir_all(top).unwrap();
    }
}
