//! Films skins for the README, without showing them. The springs, throws, states and scripts are Reshell's own; the
//! windows, the mouse and the clock are made up, so the film comes out the same every time and holds nothing of the
//! person's. Run it with `python docs/art/film.py`, which makes one moving picture of the frames.
use super::{Sample, made_up, sample};
mod frosted;
use crate::act::event;
use crate::draw::still::Known;
use crate::draw::{Ctx, Images, Sheet};
use crate::events::Image;
use crate::flat::{self, Desk};
use crate::fonts::Lettering;
use crate::paint::Fonts;
use crate::screens::Effects;
use crate::watch;
use reshell_script::{Given, Machine, Outcome};
use reshell_skin::flight::{self, Flight};
use reshell_skin::*;
use smooth_compose::Gfx;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

const RATE: u32 = 20;
/// The only screen there is.
const HERE: isize = 1;

/// A skin that is on, with what `App` and `Desk` keep for it.
struct Actor {
    skin: Skin,
    session: Session,
    /// By panel.
    scripts: BTreeMap<usize, Machine<Who>>,
    images: Images,
    letters: Lettering,
    /// By the key of the panel. The scene is the one it was last told about.
    sheets: BTreeMap<String, (Sheet, Scene)>,
    known: Known,
    /// When a thrown panel meets the edge.
    walls: Vec<(Instant, String, Record)>,
}

/// The panel in the hand.
struct Held {
    actor: usize,
    key: String,
    /// How far the hand is from its corner.
    grip: (f32, f32),
    /// Where the hand was, with the time.
    way: Vec<(f32, f32, f32)>,
}

struct Studio {
    gfx: Rc<Gfx>,
    sample: Sample,
    /// Every window there has been. One that closes falls out with its icon.
    windows: Vec<App>,
    active: Option<u64>,
    cast: Vec<Actor>,
    began: Instant,
    now: Instant,
    frame: u32,
    mouse: (f32, f32),
    down: bool,
    screen: (f32, f32),
    /// Behind it all. `None`: a plain wallpaper.
    wall: Option<Image>,
    held: Option<Held>,
    to: PathBuf,
    /// The place of the mouse in each frame. The pointer is not of Reshell, so it is painted later.
    way: String,
}

/// How a hand goes to a place and stops there.
fn soft(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Studio {
    /// `cast`: the files of the skins.
    fn new(to: PathBuf, cast: &[PathBuf], screen: (f32, f32), wall: Option<Image>) -> Studio {
        let gfx = crate::paint::painter().unwrap();
        let now = Instant::now();
        let mut s = Studio {
            gfx,
            sample: Sample::new(),
            windows: vec![],
            active: Some(1),
            cast: vec![],
            began: now,
            now,
            frame: 0,
            mouse: (760.0, 300.0),
            down: false,
            screen,
            wall,
            held: None,
            to,
            way: String::new(),
        };
        for file in cast {
            let (name, folder) = (file.display(), file.parent().unwrap());
            let mut live = LiveSkin::new(parse("").unwrap());
            live.offer(watch::folder(file), &reshell_script::check);
            assert!(live.problems().is_none(), "{name}");
            let (given, _) = sample::read(live.skin(), folder).unwrap();
            live.set_answers(given.ask.clone());
            let skin = live.skin().clone();
            let mut session = Session::default();
            session.adopt(&skin);
            (session.ask, session.fed) = (given.ask, given.fed);
            let mut scripts = BTreeMap::new();
            for (i, p) in skin.panels.iter().enumerate() {
                let Some(script) = &p.script else { continue };
                let world = world(&s.sample, s.active);
                let given = Given { world: &world, my: &session.my, fed: &session.fed, seconds: 0.0 };
                let who = itself(&skin, i);
                let (m, out) =
                    Machine::start(script, &live.scripts()[script], &skin, &given, now, who).unwrap();
                session.my = out.my;
                scripts.insert(i, m);
            }
            session.tell_trees(&skin);
            let images = Images::new(folder.into());
            let letters = Lettering::new(file.clone());
            letters.follow(&skin);
            s.cast.push(Actor {
                skin,
                session,
                scripts,
                images,
                letters,
                sheets: BTreeMap::new(),
                known: HashMap::new(),
                walls: vec![],
            });
        }
        s
    }

    /// Film for this long, while the mouse goes there.
    fn roll(&mut self, seconds: f32, to: Option<(f32, f32)>) {
        self.go(seconds, to, soft);
    }

    fn go(&mut self, seconds: f32, to: Option<(f32, f32)>, pace: fn(f32) -> f32) {
        let (from, frames) = (self.mouse, (seconds * RATE as f32).round().max(1.0));
        for i in 1..=frames as u32 {
            if let Some(to) = to {
                let t = pace(i as f32 / frames);
                self.mouse = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            }
            self.now = self.began + Duration::from_secs(1) * self.frame / RATE;
            self.carry();
            self.follow();
            self.shoot();
            self.frame += 1;
        }
    }

    fn at(&self) -> f32 {
        self.now.duration_since(self.began).as_secs_f32()
    }

    /// The panel in the hand goes with it.
    fn carry(&mut self) {
        let t = self.at();
        let Some(Held { actor, key, grip, way }) = &mut self.held else { return };
        way.push((t, self.mouse.0, self.mouse.1));
        let session = &mut self.cast[*actor].session;
        let name = key.split('@').next().unwrap().to_string();
        session.spots.insert(name, (self.mouse.0 - grip.0, self.mouse.1 - grip.1));
        session.dragged = Some(key.clone());
    }

    /// What waits is due, and the mouse is on something.
    fn follow(&mut self) {
        for a in 0..self.cast.len() {
            let actor = &mut self.cast[a];
            actor.session.wake(&actor.skin, self.now);
            let met = actor.walls.extract_if(.., |w| w.0 <= self.now).collect::<Vec<_>>();
            for (_, key, e) in met {
                self.fire(a, &key, Trigger::Wall, e);
            }
            for panel in self.cast[a].scripts.keys().copied().collect::<Vec<_>>() {
                while self.call(a, panel, |m, given, now| m.wake(given, now)) {}
            }
            self.obey(a);
            let mouse = self.mouse;
            let hit = self.hit(a).filter(|_| self.held.is_none());
            let session = &mut self.cast[a].session;
            if hit.is_some() {
                session.mouse = mouse;
            }
            session.hover = hit;
        }
    }

    fn hit(&self, a: usize) -> Option<String> {
        let all = self.cast[a].sheets.values().filter(|s| s.1.seen());
        all.filter_map(|(_, s)| s.hit(self.mouse.0, self.mouse.1)).map(|n| n.key.clone()).next()
    }

    /// Where a part is, on the screen.
    fn middle(&self, key: &str) -> (f32, f32) {
        for (_, s) in self.cast.iter().flat_map(|a| a.sheets.values()) {
            if let Some(n) = s.body.find(key) {
                let r = if n.touch.w > 0.0 { n.touch } else { n.rect };
                return (r.cx() + s.body.look.x, r.cy() + s.body.look.y);
            }
        }
        let all: Vec<_> = self.cast.iter().flat_map(|a| a.known.keys()).collect();
        panic!("There is no {key}, only {all:?}");
    }

    /// Whatever the mouse is on.
    fn press(&mut self) {
        self.down = true;
        for a in 0..self.cast.len() {
            let hit = self.hit(a);
            let open = |s: &&(Sheet, Scene)| s.1.open;
            let left: Vec<String> = match hit {
                None => self.cast[a].sheets.values().filter(open).map(|s| s.1.key.clone()).collect(),
                Some(_) => vec![],
            };
            for key in left {
                self.fire(a, &key, Trigger::ClickOutside, Record::new());
            }
            self.cast[a].session.pressed = hit;
        }
        self.roll(0.12, None);
    }

    fn click(&mut self) {
        self.press();
        self.down = false;
        for a in 0..self.cast.len() {
            if let Some(key) = self.cast[a].session.pressed.take() {
                self.fire(a, &key, Trigger::Click, Record::new());
            }
        }
    }

    fn grab(&mut self) {
        let a = (0..self.cast.len()).find(|a| self.hit(*a).is_some()).expect("something to take");
        let key = self.hit(a).unwrap().split('/').next().unwrap().to_string();
        self.press();
        let s = &self.cast[a].sheets[&key].1.body;
        let grip = (self.mouse.0 - s.look.x - s.rect.x, self.mouse.1 - s.look.y - s.rect.y);
        self.cast[a].session.pressed = None;
        self.held = Some(Held { actor: a, key, grip, way: vec![] });
    }

    /// Let go of the panel in the hand, as `hand.rs` does it.
    fn throw(&mut self) {
        self.down = false;
        let Held { actor: a, key, way, .. } = self.held.take().unwrap();
        let speed = flight::speed(&way);
        let actor = &mut self.cast[a];
        actor.session.dragged = None;
        let (sheet, scene) = actor.sheets.get_mut(&key).unwrap();
        let panel = &actor.skin.panels[scene.panel];
        let (throw, size) = (panel.throw.unwrap(), (scene.body.rect.w, scene.body.rect.h));
        let spot = actor.session.spots.get_mut(&panel.name).unwrap();
        let x = Flight::new(spot.0, speed.0, (0.0, self.screen.0 - size.0), throw);
        let y = Flight::new(spot.1, speed.1, (0.0, self.screen.1 - size.1), throw);
        *spot = (x.at(x.time()).0, y.at(y.time()).0);
        for (i, f) in [&x, &y].into_iter().enumerate() {
            for (t, s) in &f.walls {
                let e = event(&[("speed", *s as f64), ("upright", (i == 0) as u8 as f64)]);
                actor.walls.push((self.now + Duration::from_secs_f32(*t), key.clone(), e));
            }
        }
        sheet.fly(x, y, self.now).unwrap();
        self.fire(a, &key, Trigger::Drop, event(&[("speed", speed.0.hypot(speed.1) as f64)]));
    }

    fn fire(&mut self, a: usize, key: &str, t: Trigger, event: Record) {
        let actor = &mut self.cast[a];
        let Some((_, scene)) = actor.sheets.values().find(|s| within(key, &s.1.key)) else { return };
        let Some((key, todo)) = answers(&actor.skin, scene, key, t) else { return };
        let app = scene.body.find(&key).and_then(|n| n.app);
        let who = Who { panel: scene.panel, screen: HERE, key, app, event };
        actor.session.run(&actor.skin, todo, &who, self.now);
        self.obey(a);
    }

    /// Do what the actions and the scripts of a skin ask for.
    fn obey(&mut self, a: usize) {
        for e in self.cast[a].session.effects() {
            match e {
                Effect::SwitchWindow(id) | Effect::ShowWindow(id) => self.active = Some(id),
                Effect::Run(f, who) => {
                    let actor = &self.cast[a];
                    let item = actor.session.entry(&actor.skin, &who.key).cloned();
                    self.call(a, who.panel, |m, given, now| {
                        let done = m.call(&f, &who.event, item.as_ref(), given, now, who.clone());
                        Some(done.map(|out| (who.clone(), out)))
                    });
                }
                Effect::RemoveItem(id) => self.remove(a, &id),
                e => panic!("not in this film: {e:?}"),
            }
        }
    }

    /// What Reshell does with an item that the person has removed: the sources say what is left.
    fn remove(&mut self, a: usize, id: &str) {
        let Actor { skin, session, .. } = &mut self.cast[a];
        for f in skin.feeds.iter().filter(|f| matches!(f.from, Origin::Items(_))) {
            let mut left = made_up::answer(&f.from);
            left.list.retain(|i| i["id"].show() != id);
            left.values.insert("removed".into(), Val::Flag(true));
            session.hear(&f.name, &Rc::new(left));
        }
    }

    /// False: the script had nothing to do.
    fn call(
        &mut self,
        a: usize,
        panel: usize,
        f: impl FnOnce(&mut Machine<Who>, &Given, Instant) -> Option<Result<(Who, Outcome), Problem>>,
    ) -> bool {
        let seconds = self.at() as f64;
        let actor = &mut self.cast[a];
        let world = world(&self.sample, self.active);
        let given = Given { world: &world, my: &actor.session.my, fed: &actor.session.fed, seconds };
        let Some(done) = f(actor.scripts.get_mut(&panel).unwrap(), &given, self.now) else { return false };
        let (who, out) = done.unwrap_or_else(|p| panic!("{p}"));
        actor.session.my = out.my;
        for t in out.todo {
            let own = matches!(t, Action::State(_, None, _));
            let who = if own { itself(&actor.skin, who.panel) } else { who.clone() };
            actor.session.run(&actor.skin, &[t], &who, self.now);
        }
        true
    }

    /// Bring everything up to date and paint it as it is at this moment.
    fn shoot(&mut self) {
        let world = world(&self.sample, self.active);
        let mut stills: Vec<(Layer, usize, Scene)> = vec![];
        for (a, actor) in self.cast.iter_mut().enumerate() {
            let fonts = Fonts(&self.gfx, &actor.letters);
            let stage = Stage { skin: &actor.skin, session: &actor.session, world: &world, m: &fonts };
            let mut scenes: Vec<Scene> = vec![];
            for (panel, id) in seats(&actor.skin, &actor.session, &[Seat { id: HERE, primary: true }]) {
                scenes.push(stage.build(panel, Area { id, size: self.screen }, &scenes));
            }
            for scene in scenes {
                let first = !actor.sheets.contains_key(&scene.key);
                let held = self.held.as_ref().is_some_and(|h| h.actor == a && h.key == scene.key);
                let c = Ctx {
                    gfx: &self.gfx,
                    scale: 1.0,
                    now: self.now,
                    effects: Effects { animation: true, transparency: true, taste: None },
                    pictures: &HashMap::new(),
                    images: &actor.images,
                    letters: &actor.letters,
                    wall: None,
                    first,
                    repaint: false,
                    held,
                    carried: false,
                    hand: None,
                    place: None,
                };
                let (mut sheet, old) = match actor.sheets.remove(&scene.key) {
                    Some((sheet, old)) => (sheet, Some(old)),
                    None => (Sheet::new(&c).unwrap(), None),
                };
                sheet.update(old.as_ref(), &scene, self.screen, &c).unwrap();
                sheet.land(self.now).unwrap();
                sheet.sweep(self.now).unwrap();
                scene.body.walk(&mut |n| {
                    actor.known.insert(n.key.clone(), n.clone());
                });
                let still = sheet.still(&scene, &actor.known, (1.0, self.now));
                stills.push((actor.skin.panels[scene.panel].layer, a, still));
                actor.sheets.insert(scene.key.clone(), (sheet, scene));
            }
        }
        // From back to front, as the windows of the panels lie.
        stills.sort_by_key(|s| match s.0 {
            Layer::Desktop => 0,
            Layer::Normal => 1,
            Layer::Top => 2,
        });
        let scenes: Vec<Scene> = stills.into_iter().map(|s| s.2).collect();
        // None of these skins has pictures or fonts of its own.
        let own = (&self.cast[0].images, &self.cast[0].letters);
        let title = |id: u64| self.windows.iter().find(|w| w.id == id).map(|w| w.title.as_str());
        let letter = |id| title(id).and_then(|t| t.chars().next()).unwrap_or_else(|| self.sample.letter(id));
        let made = flat::paint(
            &self.gfx,
            &scenes,
            None,
            Desk { size: self.screen, scale: 1.0, wall: self.wall.as_ref() },
            own,
            &letter,
        )
        .unwrap();
        flat::save(&made, &self.to.join(format!("{:04}.png", self.frame))).unwrap();
        writeln!(self.way, "{} {} {}", self.mouse.0, self.mouse.1, self.down as u8).unwrap();
    }
}

fn world(sample: &Sample, active: Option<u64>) -> World<'_> {
    World { active, ..sample.world() }
}

/// The panel itself.
fn itself(skin: &Skin, panel: usize) -> Who {
    let key = format!("{}@{HERE}", skin.panels[panel].name);
    Who { panel, screen: HERE, key, app: None, event: Record::new() }
}

fn window(id: u64, title: &str) -> App {
    App { id, title: title.into(), minimised: false, attention: false, icon: Some(0), screen: HERE, used: 0 }
}

#[test]
#[ignore = "paints the film of the README: python docs/art/film.py"]
fn the_film_of_the_readme() {
    let _queue = crate::ready().unwrap();
    let to =
        PathBuf::from(std::env::var_os("RESHELL_FILM").expect("RESHELL_FILM is a folder for the frames"));
    std::fs::create_dir_all(&to).unwrap();
    let skins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
    let cast = ["notes", "toss", "dock", "bubble"].map(|n| skins.join(n).join("skin.toml"));
    let mut s = Studio::new(to.clone(), &cast, (960.0, 540.0), None);
    let titles = ["Letter to Ada", "Holiday pictures", "Music", "Weather", "Paint", "Calendar"];
    s.windows = titles.iter().zip(1..).map(|(t, id)| window(id, t)).collect();
    s.sample.apps = s.windows[..5].to_vec();
    s.cast[0].session.spots.insert("notes".into(), (40.0, 36.0));
    s.cast[1].session.spots.insert("ball".into(), (500.0, 150.0));
    // Side by side, as `App` puts bars that share an edge.
    for (a, bar, shift) in [(2, "dock", -70.0), (3, "bar", 300.0)] {
        s.cast[a].session.stands.insert((bar.into(), HERE), Stand { shift, ..Default::default() });
    }

    // Notes and windows drop in by themselves.
    s.roll(1.2, None);
    // Along the dock. A new window drops in, another falls out.
    s.roll(0.6, Some((290.0, 500.0)));
    s.roll(1.2, Some((530.0, 500.0)));
    s.sample.apps.push(s.windows[5].clone());
    s.roll(0.9, Some((420.0, 500.0)));
    s.sample.apps.retain(|a| a.id != 3);
    s.roll(0.6, None);
    // The clock.
    let clock = s.middle("bar@1/clock");
    s.roll(0.7, Some(clock));
    s.click();
    s.roll(1.3, None);
    // Take the widget, swing it round and throw it.
    let ball = s.middle("ball@1");
    s.roll(0.6, Some((ball.0, ball.1 - 42.0)));
    s.grab();
    s.roll(0.4, Some((ball.0 - 110.0, ball.1 + 60.0)));
    s.go(0.28, Some((ball.0 + 90.0, ball.1 - 80.0)), |t| t * t);
    s.throw();
    s.roll(1.9, Some((ball.0 + 60.0, ball.1 + 20.0)));
    // A note drops out, and the others move up.
    let note = s.middle("notes@1/list/note:7");
    s.roll(0.7, Some(note));
    s.click();
    s.roll(1.4, Some((note.0 + 220.0, note.1 + 110.0)));
    std::fs::write(to.join("mouse.txt"), &s.way).unwrap();
}
