//! `--render`: a picture of a skin without showing it, such as for a list of skins or to compare two versions.
//!
//! Everything in it is made up: the time, the windows, the programs and the readings. So the same skin always gives
//! the same picture, and nothing of the person's own gets into it. A skin says in `sample.json` what its web sources say.
use crate::draw::Images;
use crate::events::Image;
use crate::flat::{self, Desk};
use crate::fonts::Lettering;
use crate::paint::{Fonts, painter, picture_in};
use crate::{scripts, terminal, watch};
use reshell_skin::*;
use smooth_compose::Gfx;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use windows::Win32::Graphics::Imaging::IWICBitmap;

#[cfg(test)]
mod film;
mod made_up;
mod sample;
pub use sample::NAME as SAMPLE;

/// In pixels. Most screens have this shape, and at this size a skin is easy to compare with what it says.
const SCREEN: (f32, f32) = (1920.0, 1080.0);
/// The longest side that is read of a wallpaper.
const MOST: u32 = 8192;

struct Sample {
    data: Data,
    apps: Vec<App>,
    programs: Vec<Program>,
    tray: Vec<TrayIcon>,
    pins: Vec<Pin>,
    notices: BTreeMap<u64, u32>,
}

impl Sample {
    fn new() -> Sample {
        let network = Network { name: "Home".into(), kind: "wifi" };
        let data = Data {
            cpu: Some(24),
            memory: Some(Memory { used: 12 << 30, total: 32 << 30 }),
            time: LocalTime {
                year: 2026,
                month: 6,
                day: 18,
                weekday: 4,
                hour: 10,
                minute: 24,
                ..Default::default()
            },
            controls: Controls {
                volume: Some(60),
                muted: Some(false),
                brightness: Some(80),
                lit: None,
                network: Some(network),
                address: Address { v4: Some("192.168.1.20".into()), v6: Some("2001:db8::20".into()) },
                wifi: Some(true),
                bluetooth: Some(false),
                output: Some("Speakers".into()),
                energy: Energy {
                    battery: Some(82),
                    charging: Some(false),
                    left: Some(247),
                    plugged: Some(false),
                    mode: Some("balanced"),
                },
            },
            screens: made_up::screens(),
            language: Some(Language { short: "EN".into(), name: "English (United Kingdom)".into() }),
            taste: Some(Taste { light: false, accent: [0, 120, 212] }),
            uptime: Some(3 * 60 + 12),
            identity: Some(Identity { computer: "Desk".into(), user: "You".into() }),
            week_first: Some(1),
        };
        let apps = ["Letter to Ada", "Holiday pictures", "Music", "Weather"];
        let programs = [
            "Calculator",
            "Calendar",
            "Camera",
            "Clock",
            "Letters",
            "Maps",
            "Music",
            "Notes",
            "Paint",
            "Pictures",
            "Weather",
        ];
        let tray = ["Cloud", "Player", "Updates"];
        // Each kind has numbers of its own.
        let ids = |from: u64| from..;
        Sample {
            data,
            apps: apps
                .iter()
                .zip(ids(1))
                .map(|(t, id)| App {
                    id,
                    title: t.to_string(),
                    minimised: id == 3,
                    attention: id == 4,
                    icon: Some(0),
                    screen: 1,
                    used: 0,
                })
                .collect(),
            programs: programs
                .iter()
                .zip(ids(100))
                .map(|(n, id)| Program {
                    id,
                    name: n.to_string(),
                    icon: Some(0),
                    recent: id < 104,
                    pinned: (id >= 104).then_some(id as usize),
                })
                .collect(),
            tray: tray
                .iter()
                .zip(ids(200))
                .map(|(n, id)| TrayIcon { id, name: n.to_string(), tip: n.to_string(), icon: Some(0) })
                .collect(),
            // The music is playing, and the letters are closed.
            pins: vec![
                Pin { id: 104, name: "Letters".into(), icon: Some(0), windows: vec![] },
                Pin { id: 106, name: "Music".into(), icon: Some(0), windows: vec![3] },
            ],
            notices: BTreeMap::from([(104, 2), (4, 1)]),
        }
    }
    fn world(&self) -> World<'_> {
        World {
            data: &self.data,
            // The same everywhere, whoever paints it.
            names: DayNames::english(),
            apps: &self.apps,
            programs: &self.programs,
            tray: &self.tray,
            active: Some(1),
            pins: &self.pins,
            notices: &self.notices,
        }
    }
    fn letter(&self, id: u64) -> char {
        let name = match id {
            made_up::COVERS.. => return made_up::letter(id).unwrap_or('?'),
            200.. => self.tray.iter().find(|t| t.id == id).map(|t| &t.name),
            100.. => self.programs.iter().find(|p| p.id == id).map(|p| &p.name),
            _ => self.apps.iter().find(|a| a.id == id).map(|a| &a.title),
        };
        name.and_then(|n| n.chars().next()).unwrap_or('?')
    }
}

/// `file` is the skin, `to` the picture. `open`: with all panels open, also those that a click opens.
/// `theme`: the colours that lie over its own. `wall`: a picture to paint it on.
/// `zoom`: how large the person has it, in percent. Gives the texts that did not fit. This thread needs a
/// dispatcher queue and COM.
pub fn render(
    file: &Path,
    to: &Path,
    open: bool,
    theme: &Colors,
    wall: Option<&Path>,
    zoom: u16,
) -> Result<Vec<String>, String> {
    if !to.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return Err(format!("The picture is a .png file, and {} is not called that", to.display()));
    }
    let read = |p: &Path| std::fs::read(p).ok().and_then(|b| picture_in(&b, MOST));
    let wall = wall.map(|p| read(p).ok_or_else(|| format!("{} cannot be read as a picture", p.display())));
    let wall = wall.transpose()?;
    let gfx = painter().map_err(|e| format!("Windows cannot paint: {e}"))?;
    // From here on they are collected.
    gfx.shared.cut();
    let (made, _, more) = painted(&gfx, file, open, theme, wall.as_ref(), zoom)?;
    flat::save(&made, to).map_err(|e| format!("{} cannot be written: {e}", to.display()))?;
    let all: BTreeSet<String> = gfx.shared.cut().into_iter().chain(more).collect();
    Ok(all.into_iter().collect())
}

/// Of the picture that stands for a skin in the control panel, in pixels.
const SMALL: (f32, f32) = (640.0, 400.0);
/// What of the desktop is around the panels in it.
const AROUND: f32 = 24.0;
/// It shows the panels no larger than this.
const LARGEST: f32 = 0.6;

/// The picture that stands for a skin whose maker has made none: its panels with a little around them, as they are at rest, or all
/// open when nothing is to be seen then. `tools/make-previews.py` does the same for ours, with a choice for each.
pub fn preview(file: &Path, to: &Path) -> Result<(), String> {
    let gfx = painter().map_err(|e| format!("Windows cannot paint: {e}"))?;
    let (mut made, mut scenes, _) = painted(&gfx, file, false, &Colors::new(), None, 100)?;
    if scenes.is_empty() {
        (made, scenes, _) = painted(&gfx, file, true, &Colors::new(), None, 100)?;
    }
    gfx.shared.cut();
    let part = part_of(&scenes.iter().map(|s| s.body.rect).collect::<Vec<_>>()).ok_or("It shows nothing")?;
    flat::cut(&made, part, SMALL.0)
        .and_then(|small| flat::save(&small, to))
        .map_err(|e| format!("{} cannot be written: {e}", to.display()))
}

/// The part of the screen that has all of these in it, in the shape of the small picture as far as the screen allows.
fn part_of(all: &[Rect]) -> Option<Rect> {
    let (first, rest) = all.split_first()?;
    let whole = rest.iter().fold(*first, |a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
    });
    let k = ((whole.w + 2.0 * AROUND) / SMALL.0).max((whole.h + 2.0 * AROUND) / SMALL.1).max(LARGEST);
    let (w, h) = ((SMALL.0 * k).min(SCREEN.0).floor(), (SMALL.1 * k).min(SCREEN.1).floor());
    let one =
        |at: f32, long: f32, part: f32, most: f32| (at + (long - part) / 2.0).clamp(0.0, most - part).floor();
    Some(rect(one(whole.x, whole.w, w, SCREEN.0), one(whole.y, whole.h, h, SCREEN.1), w, h))
}

/// What was made, the panels that are in it, and the texts of the skin's own fonts that did not fit.
type Painted = (IWICBitmap, Vec<Scene>, Vec<String>);

fn painted(
    gfx: &std::rc::Rc<Gfx>,
    file: &Path,
    open: bool,
    theme: &Colors,
    wall: Option<&Image>,
    zoom: u16,
) -> Result<Painted, String> {
    let wrong = |p: &Problems| format!("{}\n{p}", file.display());
    let mut live = LiveSkin::new(parse("").map_err(|e| e.to_string())?);
    live.set_theme(theme);
    live.offer(watch::folder(file), &reshell_script::check);
    if let Some(p) = live.problems() {
        return Err(wrong(p));
    }
    live.left_out().iter().for_each(|l| terminal::say(&l.what));
    let (given, note) = sample::read(live.skin(), file.parent().unwrap_or(Path::new("")))?;
    note.iter().for_each(terminal::say);
    live.set_answers(given.ask.clone());
    let mut skin = live.skin().clone();
    if open {
        skin.panels.iter_mut().for_each(|p| p.open = true);
    }
    let sample = Sample::new();
    let world = sample.world();
    let mut session =
        scripts::run_once(&skin, live.scripts(), &world, given.ask, given.fed).map_err(|p| wrong(&p))?;
    session.tell_trees(&skin);
    let letters = Lettering::new(file.into());
    letters.follow(&skin);
    letters.cut();
    // A font of the skin is not for the plain painter, which takes that of Windows then.
    gfx.shared.set_family(&skin.font);
    letters.missing(&skin).iter().for_each(|f| terminal::say(Lettering::lacks(f)));
    letters.bad().iter().for_each(|b| terminal::say(format!("{b}.")));
    let fonts = Fonts(gfx, &letters);
    session.make_up_graphs(&skin, &world);
    let stage = Stage { skin: &skin, session: &session, world: &world, m: &fonts };
    // As on the screen: the pixels of the skin are larger then, and there are fewer of them.
    let scale = zoom as f32 / 100.0;
    let size = (SCREEN.0 / scale, SCREEN.1 / scale);
    let mut scenes: Vec<Scene> = vec![];
    for (panel, id) in seats(&skin, &session, &[Seat { id: 1, primary: true }]) {
        scenes.push(stage.build(panel, Area { id, size }, &scenes));
    }
    // From back to front, as the windows of the panels lie.
    scenes.sort_by_key(|s| match skin.panels[s.panel].layer {
        Layer::Desktop => 0,
        Layer::Normal => 1,
        Layer::Top => 2,
    });
    let images = Images::new(file.parent().unwrap_or(Path::new("")).into());
    // One place for each of the windows that are made up.
    let how = skin.windows.iter().find(|a| a.screens.holds(1, true)).filter(|_| open);
    let places = how.map(|a| (a, a.places(size, sample.apps.len())));
    let desk = Desk { size, scale, wall };
    let made = flat::paint(gfx, &scenes, places, desk, (&images, &letters), &|id| sample.letter(id));
    let made = made.map_err(|e| format!("Windows cannot paint this skin: {e}"))?;
    Ok((made, scenes, letters.cut()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn picture(
        gfx: &std::rc::Rc<Gfx>,
        file: &Path,
        open: bool,
        theme: &Colors,
    ) -> Result<IWICBitmap, String> {
        painted(gfx, file, open, theme, None, 100).map(|p| p.0)
    }
    fn pixels(b: &IWICBitmap) -> Vec<u8> {
        let mut px = vec![0u8; SCREEN.0 as usize * SCREEN.1 as usize * 4];
        unsafe { b.CopyPixels(std::ptr::null(), SCREEN.0 as u32 * 4, &mut px).unwrap() };
        px
    }
    /// How many pixels are not the same.
    fn differ(a: &[u8], b: &[u8]) -> usize {
        a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
    }

    #[test]
    fn every_skin_gives_a_picture_without_a_window() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let skins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
        let empty = std::env::temp_dir().join(format!("reshell-render-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(empty.join("skin.toml"), "").unwrap();
        let nothing = pixels(&picture(&gfx, &empty.join("skin.toml"), true, &Colors::new()).unwrap());
        let mut seen = 0;
        for skin in std::fs::read_dir(skins).unwrap().flatten() {
            let file = skin.path().join("skin.toml");
            let text = std::fs::read_to_string(&file).unwrap();
            let left_out = reshell_skin::parse_telling(&text, &Colors::new()).unwrap().1;
            assert_eq!(left_out, [], "{}", file.display());
            let made = picture(&gfx, &file, true, &Colors::new()).unwrap_or_else(|e| panic!("{e}"));
            assert!(differ(&pixels(&made), &nothing) > 1000, "{} is empty", file.display());
            seen += 1;
        }
        assert!(seen > 5);

        // The same skin always gives the same picture.
        let starter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../skins/starter/skin.toml");
        let to = empty.join("made.png");
        render(&starter, &to, false, &Colors::new(), None, 100).unwrap();
        let made = pixels(&picture(&gfx, &starter, false, &Colors::new()).unwrap());
        // Pictures are made smaller when they are read, so only the size is compared.
        let read = crate::paint::picture(&to).unwrap();
        assert_eq!((read.w, read.h), (1024, 576));
        assert_eq!(differ(&made, &pixels(&picture(&gfx, &starter, false, &Colors::new()).unwrap())), 0);
        assert!(render(&starter, &empty.join("made.jpg"), false, &Colors::new(), None, 100).is_err());
        std::fs::remove_dir_all(empty).unwrap();
    }

    #[test]
    fn with_a_zoom_the_picture_keeps_its_size_and_the_panels_grow() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins/calendar/skin.toml");
        let of = |zoom| painted(&gfx, &file, false, &Colors::new(), None, zoom).unwrap();
        let ((plain, small, _), (large, big, _)) = (of(100), of(150));
        // Also reads all of it, so the picture has as many pixels as ever.
        assert!(differ(&pixels(&plain), &pixels(&large)) > 1000);
        let (a, b) = (small[0].body.rect, big[0].body.rect);
        assert!((a.w - b.w).abs() < 0.5 && (a.h - b.h).abs() < 0.5, "in its own pixels nothing changes");
        // It keeps its distance to the edge in its own pixels, so on the screen that grows as well.
        let right = |r: Rect, k: f32| SCREEN.0 / k - r.right();
        assert!((right(a, 1.0) - right(b, 1.5)).abs() < 1.0 || (a.x - b.x).abs() < 1.0, "{a:?} {b:?}");
    }

    #[test]
    fn a_skin_without_a_picture_gets_one_of_its_panels() {
        let all = |r: &[Rect]| part_of(r).unwrap();
        // A small one keeps its size, in a corner as well, and a bar has the whole width.
        assert_eq!(all(&[rect(900.0, 500.0, 100.0, 60.0)]), rect(758.0, 410.0, 384.0, 240.0));
        assert_eq!(all(&[rect(1800.0, 0.0, 120.0, 50.0)]), rect(1536.0, 0.0, 384.0, 240.0));
        assert_eq!(all(&[rect(0.0, 1040.0, 1920.0, 40.0)]), rect(0.0, 0.0, 1920.0, 1080.0));
        assert!(part_of(&[]).is_none());
        let _queue = crate::ready().unwrap();
        let skin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins/calendar/skin.toml");
        let to = std::env::temp_dir().join(format!("reshell-preview-{}.png", std::process::id()));
        preview(&skin, &to).unwrap();
        let made = crate::paint::picture(&to).unwrap();
        assert!(made.w == 640 && (300..=400).contains(&made.h), "{} by {}", made.w, made.h);
        std::fs::remove_file(to).unwrap();
    }

    #[test]
    fn frosted_glass_shows_the_picture_behind_it() {
        let _queue = crate::ready().unwrap();
        let gfx = painter().unwrap();
        let folder = std::env::temp_dir().join(format!("reshell-frost-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("skin.toml");
        // White on the left and blue on the right, and the middle of a panel in each half.
        let wall: Vec<u8> =
            (0..32).flat_map(|i| if i % 8 < 4 { [255; 4] } else { [200, 60, 20, 255] }).collect();
        let wall = Image { w: 8, h: 4, bgra: wall };
        let at = |tint: &str| {
            let skin = format!(
                "[panel.a]\nbackdrop='frost'\nbackground='{tint}'\nwidth=1600\nheight=400\nplace='center'\nshadow=0\n"
            );
            std::fs::write(&file, skin).unwrap();
            let made = pixels(&painted(&gfx, &file, false, &Colors::new(), Some(&wall), 100).unwrap().0);
            [480, 1480].map(|x| {
                let one = (540 * SCREEN.0 as usize + x) * 4;
                [0, 1, 2].map(|c| u32::from(made[one + c]))
            })
        };
        let [white, blue] = at("#00000080");
        // White is held back to 0.7, and half of that is left below the tint.
        assert!(white.iter().all(|c| c.abs_diff(89) < 4), "{white:?}");
        assert!(blue[0] > blue[2] + 60, "{blue:?}");
        let [white, blue] = at("#ffffff80");
        assert!(white.iter().all(|c| *c > 250) && blue.iter().all(|c| *c > 160), "{white:?} {blue:?}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn it_says_which_texts_do_not_fit() {
        let _queue = crate::ready().unwrap();
        let folder = std::env::temp_dir().join(format!("reshell-cut-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let skin = "[panel.a]\ncontent=['b','c']\n[part.b]\ntext='Much too long for this'\nwidth=40\nwrap=false\n\
                    [part.c]\ntext='Short'\n";
        std::fs::write(folder.join("skin.toml"), skin).unwrap();
        let cut = render(&folder.join("skin.toml"), &folder.join("a.png"), false, &Colors::new(), None, 100)
            .unwrap();
        assert_eq!(cut, ["Much too long for this"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_sign_looks_as_in_the_language_of_the_person() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        // Both come with Windows, but not with every Windows.
        if !["Yu Gothic UI", "Microsoft YaHei UI"].iter().all(|f| gfx.shared.has_family(f)) {
            return;
        }
        let folder = std::env::temp_dir().join(format!("reshell-sign-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("skin.toml");
        std::fs::write(&file, "[panel.a]\ncontent=['b']\n[part.b]\ntext='\u{76f4}'\ntext_size=60\n").unwrap();
        let made = |tag| {
            gfx.shared.set_locale(tag);
            pixels(&picture(&gfx, &file, false, &Colors::new()).unwrap())
        };
        assert!(differ(&made("ja-JP"), &made("zh-CN")) > 100);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_picture_shows_boxes_turned_faded_and_cut_off() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let folder = std::env::temp_dir().join(format!("reshell-flat-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("skin.toml");
        let panel = "[panel.a]\nplace='center'\nwidth=200\nheight=200\npadding=0\nradius=0\nborder_width=0\n\
                     shadow=0\nbackdrop='none'\nbackground='#000000'\ncontent=['b']\n[part.b]\ntype='shape'\nalign='top'\n";
        let at = |part: &str, x: usize, y: usize| {
            std::fs::write(&file, format!("{panel}{part}")).unwrap();
            let px = pixels(&picture(&gfx, &file, true, &Colors::new()).unwrap());
            let i = (y * SCREEN.0 as usize + x) * 4;
            [px[i + 2], px[i + 1], px[i]]
        };
        let red = "width=100\nheight=20\nbackground='#ff0000'\n";
        let (x, y) = (960, 540);
        assert_eq!(at("width=1\n", x, y), [0, 0, 0]);
        let level = at(red, x - 45, y - 95);
        let turned = at(&format!("{red}rotate=90\n"), x - 45, y - 95);
        // Lying at the top; turned about its middle it stands upright, away from that point.
        assert_eq!((level, turned), ([255, 0, 0], [0, 0, 0]));
        assert_eq!(at(&format!("{red}rotate=90\n"), x, y - 60), [255, 0, 0]);
        let half = at(&format!("{red}opacity=0.5\n"), x - 45, y - 95);
        assert!((126..=129).contains(&half[0]) && half[1] == 0, "{half:?}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_shadow_and_an_outline_are_in_the_picture_and_move_nothing() {
        let _queue = crate::ready().unwrap();
        let gfx = Gfx::new().unwrap();
        let folder = std::env::temp_dir().join(format!("reshell-letters-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("skin.toml");
        let made = |more: &str| {
            let skin = format!(
                "[panel.a]\nplace='center'\nwidth=400\nheight=200\nbackdrop='none'\nbackground='#808080'\nshadow=0\n\
                 content=['b']\n[part.b]\ntext='Wide open'\ntext_size=40\ncolor='#ffffff'\n{more}"
            );
            std::fs::write(&file, skin).unwrap();
            pixels(&picture(&gfx, &file, true, &Colors::new()).unwrap())
        };
        let count = |px: &[u8], tone: [u8; 3]| px.chunks(4).filter(|p| p[..3] == tone).count();
        let plain = made("");
        let white = count(&plain, [255; 3]);
        assert!(white > 200);
        let lined = made("text_outline='#0000ff'\ntext_outline_width=3\n");
        assert_eq!(count(&lined, [255; 3]), white, "the letters are as they were");
        assert!(count(&lined, [255, 0, 0]) > 800, "blue all around them");
        let dark = |px: &[u8]| px.chunks(4).filter(|p| p[..3].iter().all(|c| *c < 0x70)).count();
        let shaded = made("text_shadow={color='#000000', blur=8}\n");
        assert_eq!(count(&shaded, [255; 3]), white);
        assert!(dark(&shaded) > dark(&plain) + 1000);
        assert!(
            differ(&made("italic=true\n"), &plain) > 200 && differ(&made("letter_spacing=6\n"), &plain) > 200
        );
        std::fs::remove_dir_all(folder).unwrap();
    }
}
