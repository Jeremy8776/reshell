//! From the state of things to what is on the screens: which panels there are, their scenes, and their
//! windows. A panel that is closed and gone is not worked on.
use crate::app::App;
use crate::blocks;
use crate::draw::Ctx;
use crate::hand::Hold;
use crate::menu;
use crate::notice::{Message, Notice};
use crate::paint::Fonts;
use crate::region;
use crate::screens;
use crate::view::{Taker, View};
use crate::words;
use reshell_skin::{Area, Backdrop, Layer, Place, Rect, Scene, Seat, Session, Stage, World, seats, within};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use windows::core::Result;

/// A new picture can change what is under the mouse, which can change the picture.
const MOST_ROUNDS: usize = 3;

impl App {
    /// Bring the panels up to date. Paints and moves nothing when nothing they show has changed.
    pub fn refresh(&mut self) -> Result<()> {
        self.obey_orders()?;
        self.follow_our_window()?;
        if std::mem::take(&mut self.settle) {
            self.settle_skins()?;
        }
        if self.files.news {
            self.hear(None);
        }
        self.tell_photos();
        self.end_haul();
        self.follow_carried();
        let on_grid = self.grid.snaps;
        for d in self.desks_mut().filter(|d| !d.own) {
            (d.session.on_grid, d.session.zoom) = (on_grid, (d.zoom != 1.0).then_some(d.zoom));
        }
        self.follow_edges()?;
        self.at_skins(App::refresh_desk)?;
        if self.follow_merged() {
            // Before they are painted: glass above the parts of another bar would hide them.
            self.sort_merged();
            self.at_skins(App::refresh_desk)?;
        }
        if self.follow_round()? {
            self.at_skins(App::refresh_desk)?;
        }
        // What one skin has just done can move the bar of another.
        if self.skins().any(|d| d.shown && !d.measured) && self.follow_edges()? {
            self.at_skins(App::refresh_desk)?;
        }
        if self.follow_readings() {
            self.at_skins(App::refresh_desk)?;
        }
        self.refresh_menu()?;
        let listen = self.skins().chain(self.own_menu.window.as_deref()).any(|d| d.listens)
            || !self.widgets.chosen.is_empty();
        self.clicks.listen(listen, &self.control);
        let (news, risen) = (self.news_for_panel, self.risen);
        self.refresh_panel()?;
        self.refresh_offer()?;
        self.tell_theme()?;
        self.pile_up();
        self.follow_grid()?;
        self.follow_guides()?;
        self.follow_tiling();
        self.at_skins(|a| {
            a.ask_by_itself();
            Ok(())
        })?;
        self.follow_folders()?;
        self.follow_values();
        self.follow_twins()?;
        let risen = risen || self.risen;
        self.refresh_leave(news, risen)?;
        self.end_carried();
        // With an answer there is more to read.
        if self.skins().any(|d| d.shown && d.changed) {
            self.at_skins(App::refresh_desk)?;
            self.follow_readings();
        }
        // Last, because now it is known how large all of them are. Once more, when what has moved is another size there.
        for _ in 0..MOST_ROUNDS {
            if !self.settle_widgets() {
                break;
            }
            self.at_skins(App::refresh_desk)?;
        }
        // Whatever has come to the top by now.
        self.sort_merged();
        Ok(())
    }

    pub fn refresh_desk(&mut self) -> Result<()> {
        if self.desk.shown {
            self.follow_graphs();
            for round in 0..MOST_ROUNDS {
                if !std::mem::take(&mut self.desk.changed) {
                    break;
                }
                self.desk.measured &= round == 0;
                self.follow_peeks();
                self.build()?;
                self.hover_again();
                self.follow_triggers();
                self.follow_keys();
                self.follow_landing();
                self.follow_text();
                self.follow_controls();
                self.follow_previews();
                self.follow_graphs();
            }
            self.schedule()?;
        }
        if std::mem::take(&mut self.desk.scripts.news) {
            // The page about it has to say so as well.
            (self.desk.untold, self.news_for_panel) = (true, true);
        }
        if std::mem::take(&mut self.desk.untold) {
            self.tell()?;
        }
        Ok(())
    }

    pub fn places(&self) -> Vec<(usize, isize)> {
        let all: Vec<Seat> = self.screens.iter().map(|s| Seat { id: s.id, primary: s.primary }).collect();
        seats(self.desk.live.skin(), &self.desk.session, &all)
    }

    fn build(&mut self) -> Result<()> {
        self.use_fonts();
        let places = self.places();
        let now = Instant::now();
        self.desk.session.follow_hiding(self.desk.live.skin(), &places, now);
        if !matches!(self.desk.hold, Hold::Band(_)) {
            // The hand can lose it for many reasons, and the picture must not keep it.
            self.desk.session.band = None;
        }
        let skin = self.desk.live.skin();
        self.desk.session.tell_chosen(skin);
        self.desk.session.tell_trees(skin);
        let key = |p: usize, id: isize| format!("{}@{id}", skin.panels[p].name);
        let (through, zoom) = (self.desk.goes_through(), self.desk.zoom);
        self.desk.views.retain(|v| {
            places.iter().any(|(p, id)| {
                v.key == key(*p, *id)
                    && v.layer() == skin.panels[*p].layer
                    && v.window == skin.panels[*p].window
                    && v.through == skin.lets_through(*p, through)
            }) && self.screens.iter().any(|s| s.zoomed(zoom) == v.screen)
        });
        // One that stood beside the skin editor is in its own place again when it opens the next time.
        let (views, s) = (&self.desk.views, &self.desk.session);
        let open: Vec<bool> = (0..skin.panels.len()).map(|p| s.is_open(skin, p)).collect();
        let seen = |name: &String| {
            skin.panel(name).is_some_and(|p| open[p] || views.iter().any(|v| v.shown() && v.panel == p))
        };
        self.desk.session.aside.retain(|n, _| seen(n));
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
            names: region::of(self.desk.live.skin(), self.names),
            apps: &self.buttons,
            programs: &self.programs.list,
            tray: &self.tray_icons.list,
            active: self.active.map(|a| a as u64),
            pins: &self.bar.pins,
            notices: self.bar.notices(&self.desk),
        };
        let fonts = Fonts(&self.gfx, &self.desk.letters);
        let mut done: BTreeMap<isize, Vec<Scene>> = BTreeMap::new();
        for (p, id) in places {
            let Some(screen) = self.its_screen(id) else { continue };
            if !wanted.contains(&(p, id)) {
                continue;
            }
            let others = done.entry(id).or_default();
            let area = Area { id, size: screen.area() };
            let make =
                |session: &Session| Stage { skin, session, world: &world, m: &fonts }.build(p, area, others);
            let mut scene = make(&self.desk.session);
            if self.desk.own {
                words::handles(&mut scene.body);
            }
            let key = key(p, id);
            if scene.open || shown(&self.desk.views, &key) {
                let wall = (scene.backdrop == Backdrop::Bent)
                    .then(|| self.walls.of(&self.gfx, &screen, &self.screens))
                    .flatten();
                let moves = self.widget_moves(&skin.panels[p].name);
                let (work, full) = (screen.work, screen.full);
                let off = ((work.left - full.left) as f32, (work.top - full.top) as f32);
                let mut c = Ctx {
                    gfx: &self.gfx,
                    scale: screen.scale,
                    now,
                    effects: self.desk.hold.effects(&key, self.effects),
                    pictures: &self.pictures,
                    images: &self.desk.images,
                    letters: &self.desk.letters,
                    wall: wall.as_deref().map(|w| (w, off)),
                    first: false,
                    repaint: self.desk.repaint,
                    held: self.desk.hold.holds(&key)
                        || self.hauls(&skin.panels[p].name)
                        || self.desk.session.aside.get(&skin.panels[p].name).is_some_and(|a| a.held),
                    carried: moves.carried,
                    hand: moves.hand,
                    place: moves.place,
                };
                let panel = &skin.panels[p];
                let i = match self.desk.views.iter().position(|v| v.key == key) {
                    Some(i) => i,
                    None => {
                        let ordinary = self.desk.control_panel() || panel.window;
                        let kind = if ordinary {
                            Taker::Framed { files: panel.explorer.is_some() }
                        } else if skin.lets_through(p, through) {
                            Taker::Nobody
                        } else {
                            Taker::Panel
                        };
                        let mut v = View::new(key, p, panel.layer, kind, screen, &c)?;
                        if panel.window {
                            v.window = true;
                            crate::sizing::mark(v.input().0);
                        }
                        self.desk.session.minimised.remove(&panel.name);
                        v.cover(self.covered.contains(&id));
                        self.desk.views.push(v);
                        self.desk.views.len() - 1
                    }
                };
                let edge = self.desk.session.edge(skin, p);
                let from_window = !panel.open && self.desk.views.iter().any(|v| v.window && v.shown());
                let view = &mut self.desk.views[i];
                if !view.shown() {
                    view.from_window = from_window;
                    view.cover(self.covered.contains(&id));
                }
                view.panel = p;
                view.under_mouse = self.desk.session.hover.as_ref().is_some_and(|h| within(h, &view.key));
                if self.desk.repaint {
                    view.forget_strip();
                }
                let opens = !view.shown();
                if opens {
                    view.fresh = true;
                    self.risen = true;
                    self.uses += 1;
                    self.desk.used = self.uses;
                    self.pile |= panel.layer == Layer::Desktop;
                }
                if std::mem::take(&mut view.anew) || opens {
                    c.first = true;
                    if !self.desk.starting {
                        // It opens: from what it looks like closed.
                        let closed = self.desk.session.while_closed(&panel.name, make);
                        view.apply(closed, panel, edge, &c)?;
                        c.first = false;
                    }
                }
                view.apply(scene.clone(), panel, edge, &c)?;
            }
            others.push(scene);
        }
        (self.desk.starting, self.desk.repaint) = (false, false);
        Ok(())
    }

    /// Panels that show themselves while the mouse rests on a window's button.
    fn follow_peeks(&mut self) {
        let views = &self.desk.views;
        let window = |key: &str| {
            let v = views.iter().find(|v| within(key, &v.key))?;
            v.scene.as_ref()?.body.find(key)?.app
        };
        let there =
            |id: u64| self.buttons.iter().any(|b| b.id == id) || self.bar.pins.iter().any(|p| p.id == id);
        if self.desk.session.follow_peeks(self.desk.live.skin(), &window, &there, Instant::now()) {
            self.effects_now();
        }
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

    /// Screens, room at their edges, and how Windows is set to look may have changed.
    pub fn look_at_screens(&mut self) -> Result<()> {
        self.reserved = if self.wants_room() {
            self.measure_all()?;
            blocks::rooms(&self.rows())
        } else {
            vec![]
        };
        let screens = self.takeover.arrange(&self.reserved, screens::list())?;
        self.news.follow_pile(self.takeover.below_covers());
        self.check_wallpaper();
        let effects = screens::effects();
        let repaint = self.gfx.recover() | self.walls.stale(&screens);
        if screens != self.screens || effects != self.effects || repaint {
            self.walls.forget();
            let before = std::mem::replace(&mut self.screens, screens);
            self.effects = effects;
            self.hauled.clear();
            self.drop_carried();
            self.all_home();
            self.data.taste = effects.taste;
            self.keep_panel_in_place(&before);
            // Some may be gone, and others back.
            self.recall_all();
            self.themes.untold = true;
            for d in self.desks_mut().filter(|d| d.shown) {
                d.hold = Default::default();
                let s = &mut d.session;
                (s.hover, s.pressed, s.dragged) = (None, None, None);
                (d.repaint, d.starting, d.changed) = (true, true, true);
                (d.measured, d.untold) = (false, true);
            }
            self.look_at_windows();
        } else if self.takeover.on() {
            // There may be new covers.
            self.look_at_windows();
        }
        // Also when only the name or the rate is another one.
        if self.reads.screens {
            self.learn_screens();
        }
        Ok(())
    }

    /// Windows' own icons on the desktop went or came back, or did not.
    pub fn icons_changed(&mut self) {
        if let Some(Err(problem)) = self.takeover.icon_news() {
            menu::tell(self.control.0, &problem);
        }
        self.news_for_panel = true;
    }

    /// Show the panels where they belong now, and say what went wrong.
    pub fn taskbar_changed(&mut self, done: std::result::Result<(), String>) -> Result<()> {
        self.look_at_screens()?;
        self.news_for_panel = true;
        if let Err(problem) = done {
            menu::tell(self.control.0, &problem);
        }
        Ok(())
    }

    /// Show, change or take away the message about the skin at hand.
    fn tell(&mut self) -> Result<()> {
        let Some(message) = self.message().filter(|_| self.desk.on || self.desk.own) else {
            self.desk.notice = None;
            return Ok(());
        };
        // A stopped script is told beside its panel, everything else beside the bar.
        let stopped =
            self.desk.live.problems().is_none().then(|| self.desk.scripts.stopped.first()).flatten();
        let its = |v: &&View| stopped.is_some_and(|s| self.desk.live.skin().panels[v.panel].name == s.0);
        let at_edge = |v: &&View| self.is_bar(v) && v.scene.is_some() && v.shown();
        let mut bars: Vec<&View> = self.desk.views.iter().filter(at_edge).collect();
        bars.sort_by_key(|v| !v.screen.primary);
        let theirs = self.desk.views.iter().find(|v| its(v) && v.shown() && v.scene.is_some());
        let near = theirs.or(bars.first().copied());
        let main = self.screens.iter().find(|s| s.primary).or(self.screens.first()).copied();
        // A message has the same size for all skins.
        let near_by = near.and_then(|b| self.screens.iter().find(|s| s.id == b.screen.id)).copied();
        let Some(screen) = near_by.or(main) else { return Ok(()) };
        let beside = near.and_then(|b| b.scene.as_ref()).map(|s| {
            // A bar that has hidden itself comes back to its place.
            let (x, y) = if s.body.look.opacity > 0.0 { (s.body.look.x, s.body.look.y) } else { s.rest };
            s.body.rect.offset(x, y).scale(self.desk.zoom)
        });
        // Readable whatever font the skin has chosen.
        self.use_font("");
        let old = self.desk.notice.take();
        // Those of other skins stay where they are.
        let theirs = self.desks().filter_map(|d| d.notice.as_ref()).map(|n| &n.1);
        let others: Vec<Rect> = theirs.chain(&self.themes.notice).map(|n| n.place(&screen)).collect();
        let done = match old {
            Some((_, mut n)) => n.fill(&self.gfx, &message, &screen, beside, &others).map(|_| n),
            None => Notice::show(&self.gfx, &message, &screen, beside, &others),
        };
        self.desk.notice = Some((message, done?));
        Ok(())
    }

    fn is_bar(&self, v: &View) -> bool {
        let skin = self.desk.live.skin();
        skin.panels.get(v.panel).is_some_and(|_| skin.edge(v.panel).is_some())
    }

    fn message(&self) -> Option<Message> {
        let stopped = self.desk.scripts.stopped.first();
        match self.desk.live.problems() {
            Some(p) => {
                let instead = match (self.desk.ever, self.desk.shown) {
                    (true, _) => "Still showing the last good version.",
                    (_, true) => "The built-in skin is shown instead.",
                    _ => "It is not shown.",
                };
                Some(Message::refused(&self.desk.file_name, p, instead))
            }
            None if stopped.is_some() => {
                stopped.map(|(panel, p)| Message::stopped(&self.desk.file_name, panel, p))
            }
            // The first window says the rest.
            _ if self.desk.twin.is_some() => None,
            None => {
                let (letters, skin) = (&self.desk.letters, self.desk.live.skin());
                let font = letters.missing(skin).into_iter().next();
                font.map(|f| Message::font_missing(&self.desk.file_name, &f, letters.bad()))
                    .or_else(|| Message::left_out(&self.desk.file_name, self.desk.live.left_out()))
            }
        }
    }
}
