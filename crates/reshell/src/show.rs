//! From the state of things to what is on the screens: which panels there are, their scenes, and their
//! windows. A panel that is closed and gone is not worked on.
use crate::app::App;
use crate::draw::Ctx;
use crate::menu;
use crate::notice::{Message, Notice};
use crate::paint::Fonts;
use crate::screens;
use crate::takeover::Reserve;
use crate::view::View;
use reshell_skin::{Area, Edge, Place, Scene, Seat, Session, Skin, Stage, World, seats, within};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use windows::core::Result;

/// A new picture can change what is under the mouse, which can change the picture.
const MOST_ROUNDS: usize = 3;

impl App {
    /// Bring the panels up to date. Paints and moves nothing when nothing they show has changed.
    pub fn refresh(&mut self) -> Result<()> {
        self.obey_orders()?;
        self.refresh_desk()?;
        self.refresh_panel()
    }

    pub fn refresh_desk(&mut self) -> Result<()> {
        for _ in 0..MOST_ROUNDS {
            if !std::mem::take(&mut self.desk.changed) {
                break;
            }
            if !self.desk.own {
                self.keep_room()?;
            }
            self.build()?;
            self.hover_again();
            self.follow_triggers();
            self.follow_keys();
            self.follow_text();
            self.follow_controls();
        }
        if std::mem::take(&mut self.desk.scripts.news) {
            self.tell()?;
        }
        self.schedule()
    }

    fn places(&self) -> Vec<(usize, isize)> {
        let all: Vec<Seat> = self.screens.iter().map(|s| Seat { id: s.id, primary: s.primary }).collect();
        seats(self.desk.live.skin(), &self.desk.session, &all)
    }

    fn build(&mut self) -> Result<()> {
        self.use_font(&self.desk.live.skin().font.clone());
        let places = self.places();
        let now = Instant::now();
        let skin = self.desk.live.skin();
        let key = |p: usize, id: isize| format!("{}@{id}", skin.panels[p].name);
        self.desk.views.retain(|v| {
            places.iter().any(|(p, id)| v.key == key(*p, *id) && v.layer() == skin.panels[*p].layer)
                && self.screens.contains(&v.screen)
        });
        let shown = |views: &[View], key: &str| views.iter().any(|v| v.key == key && v.shown());

        // A panel beside another one needs to know where that is, also when it cannot be seen.
        let mut wanted: BTreeSet<(usize, isize)> = BTreeSet::new();
        for (p, id) in places.iter().rev() {
            if self.desk.session.is_open(skin, *p)
                || shown(&self.desk.views, &key(*p, *id))
                || wanted.contains(&(*p, *id))
            {
                wanted.insert((*p, *id));
                let props =
                    std::iter::once(&skin.panels[*p].base).chain(skin.panels[*p].when.iter().map(|w| &w.1));
                wanted.extend(props.filter_map(|p| match p.place {
                    Some(Place::Beside { panel, .. }) => Some((panel, *id)),
                    _ => None,
                }));
            }
        }

        let world = World {
            data: &self.data,
            apps: &self.buttons,
            programs: &self.programs.list,
            active: self.active.map(|a| a as u64),
        };
        let fonts = Fonts(&self.gfx);
        let mut done: BTreeMap<isize, Vec<Scene>> = BTreeMap::new();
        for (p, id) in places {
            let Some(screen) = self.screens.iter().find(|s| s.id == id).copied() else { continue };
            if !wanted.contains(&(p, id)) {
                continue;
            }
            let others = done.entry(id).or_default();
            let area = Area { id, size: screen.area() };
            let make =
                |session: &Session| Stage { skin, session, world: &world, m: &fonts }.build(p, area, others);
            let scene = make(&self.desk.session);
            let key = key(p, id);
            if scene.open || shown(&self.desk.views, &key) {
                let mut c = Ctx {
                    gfx: &self.gfx,
                    scale: screen.scale,
                    now,
                    effects: self.effects,
                    pictures: &self.pictures,
                    images: &self.desk.images,
                    first: false,
                    repaint: self.desk.repaint,
                    held: self.desk.hold.carries(&key),
                };
                let panel = &skin.panels[p];
                let i = match self.desk.views.iter().position(|v| v.key == key) {
                    Some(i) => i,
                    None => {
                        let mut v = View::new(key, p, panel.layer, screen, &c)?;
                        v.cover(self.covered.contains(&id));
                        self.desk.views.push(v);
                        self.desk.views.len() - 1
                    }
                };
                let view = &mut self.desk.views[i];
                view.panel = p;
                if self.desk.repaint {
                    view.forget_strip();
                }
                if !view.shown() {
                    self.risen = true;
                    c.first = true;
                    if !self.desk.starting {
                        // It opens: from what it looks like closed.
                        let closed = self.desk.session.while_closed(&panel.name, make);
                        view.apply(closed, panel, &c)?;
                        c.first = false;
                    }
                }
                view.apply(scene.clone(), panel, &c)?;
            }
            others.push(scene);
        }
        (self.desk.starting, self.desk.repaint) = (false, false);
        Ok(())
    }

    /// What was under the mouse may be somewhere else now, or gone.
    fn hover_again(&mut self) {
        let Some(key) = self.desk.session.hover.clone() else { return };
        let v = self.desk.views.iter().find(|v| within(&key, &v.key));
        if v.and_then(|v| v.scene.as_ref()).is_some_and(|s| s.open && s.body.find(&key).is_some()) {
            return;
        }
        let (x, y) = crate::hand::cursor();
        let now = Instant::now();
        let to = v.filter(|v| v.scene.as_ref().is_some_and(|s| s.open)).and_then(|v| v.hit(x, y, now));
        let to = to.map(|n| n.key.clone());
        self.hover(to);
    }

    /// The panels that want room of their own, in the size they have at rest.
    fn reserves(&mut self) -> Vec<Reserve> {
        self.use_font(&self.desk.live.skin().font.clone());
        let skin = self.desk.live.skin();
        let session = self.desk.session.at_rest();
        let world =
            World { data: &self.data, apps: &self.buttons, programs: &self.programs.list, active: None };
        let fonts = Fonts(&self.gfx);
        let stage = Stage { skin, session: &session, world: &world, m: &fonts };
        let mut out = vec![];
        for (p, id) in self.places() {
            let Some(edge) = skin.edge(p).filter(|_| skin.panels[p].reserve && session.is_open(skin, p))
            else {
                continue;
            };
            let Some(s) = self.screens.iter().find(|s| s.id == id) else { continue };
            let r = stage.build(p, Area { id, size: s.area() }, &[]).body.rect;
            let thick = if edge.vertical() { r.w } else { r.h };
            out.push(Reserve { screen: id, edge, thick, margin: skin.panels[p].base.margin.unwrap_or(8.0) });
        }
        out
    }

    fn keep_room(&mut self) -> Result<()> {
        if !self.takeover.on()
            || self.desk.live.skin().panels.iter().all(|p| !p.reserve) && self.reserved.is_empty()
        {
            return Ok(());
        }
        let now = self.reserves();
        if now != self.reserved {
            self.look_at_screens()?;
        }
        Ok(())
    }

    /// Screens, room at their edges, and how Windows is set to look may have changed.
    pub fn look_at_screens(&mut self) -> Result<()> {
        self.reserved = if self.takeover.on() { self.reserves() } else { vec![] };
        let screens = self.takeover.arrange(&self.reserved, screens::list())?;
        let effects = screens::effects();
        let repaint = self.gfx.recover();
        if screens != self.screens || effects != self.effects || repaint {
            (self.screens, self.effects) = (screens, effects);
            self.at_each(|a| {
                a.desk.hold = Default::default();
                let s = &mut a.desk.session;
                (s.hover, s.pressed, s.dragged) = (None, None, None);
                (a.desk.repaint, a.desk.starting, a.desk.changed) = (true, true, true);
                Ok(())
            })?;
            self.look_at_windows();
            self.tell()?;
        } else if self.takeover.on() {
            // There may be new covers.
            self.look_at_windows();
        }
        Ok(())
    }

    /// Show the panels where they belong now, and say what went wrong.
    pub fn taskbar_changed(&mut self, done: std::result::Result<(), String>) -> Result<()> {
        self.look_at_screens()?;
        if let Err(problem) = done {
            menu::tell(self.control.0, &problem);
        }
        Ok(())
    }

    /// Show, change or take away the message about the skin.
    pub fn tell(&mut self) -> Result<()> {
        let Some(message) = self.message() else {
            self.desk.notice = None;
            return Ok(());
        };
        if self.desk.notice.as_ref().is_some_and(|n| n.0 == message) && !self.desk.starting {
            return Ok(());
        }
        // A stopped script is told beside its panel, everything else beside the bar.
        let stopped =
            self.desk.live.problems().is_none().then(|| self.desk.scripts.stopped.first()).flatten();
        let its = |v: &&View| stopped.is_some_and(|s| self.desk.live.skin().panels[v.panel].name == s.0);
        let at_edge = |v: &&View| edge(self.desk.live.skin(), v).is_some() && v.scene.is_some() && v.shown();
        let mut bars: Vec<&View> = self.desk.views.iter().filter(at_edge).collect();
        bars.sort_by_key(|v| !v.screen.primary);
        let theirs = self.desk.views.iter().find(|v| its(v) && v.shown() && v.scene.is_some());
        let near = theirs.or(bars.first().copied());
        let main = self.screens.iter().find(|s| s.primary).or(self.screens.first()).copied();
        let Some(screen) = near.map(|b| b.screen).or(main) else { return Ok(()) };
        let beside =
            near.and_then(|b| b.scene.as_ref()).map(|s| s.body.rect.offset(s.body.look.x, s.body.look.y));
        // Readable whatever font the skin has chosen.
        self.use_font("");
        let done = match self.desk.notice.take() {
            Some((_, n)) => n.fill(&self.gfx, &message, &screen, beside).map(|_| n),
            None => Notice::show(&self.gfx, &message, &screen, beside),
        };
        self.desk.notice = Some((message, done?));
        Ok(())
    }

    fn message(&self) -> Option<Message> {
        let font = &self.desk.live.skin().font;
        let stopped = self.desk.scripts.stopped.first();
        match self.desk.live.problems() {
            Some(p) => Some(Message::refused(&self.desk.file_name, p, self.desk.ever)),
            None if stopped.is_some() => stopped.map(|(panel, p)| Message::stopped(panel, p)),
            None if !font.is_empty() && !self.gfx.shared.has_family(font) => {
                Some(Message::font_missing(&self.desk.file_name, font))
            }
            None => None,
        }
    }
}

fn edge(skin: &Skin, v: &View) -> Option<Edge> {
    skin.panels.get(v.panel).and_then(|_| skin.edge(v.panel))
}
