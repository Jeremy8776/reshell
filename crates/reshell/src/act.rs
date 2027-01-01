//! What happens when: triggers find their actions here, and actions that reach beyond the skin are done.
//! Everything that waits for a time shares one timer, and without anything to wait for there is none.
use crate::app::App;
use crate::apps;
use crate::permit;
use crate::programs::is_program;
use crate::region;
use reshell_skin::{Action, Effect, Record, Scope, Trigger, Val, Who, World, answers, within};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, WindowFromPoint};
use windows::core::Result;

/// Calls of scripts that follow from each other without a pause. More than this go round in a circle.
const MOST_CALLS: usize = 100;

/// Triggers that no message from Windows sets off.
#[derive(Default)]
pub struct Clock {
    /// By the key of the panel or part.
    timers: BTreeMap<String, Instant>,
    /// The last value of what `on.change` watches.
    values: BTreeMap<String, Val>,
    /// Walls that a thrown panel is going to hit: when, which panel, and what a script gets to know.
    pub walls: Vec<(Instant, String, Record)>,
    /// When the shared timer goes off.
    set: Option<Instant>,
}

/// The value of a name in the record of an event.
pub fn event(values: &[(&str, f64)]) -> Record {
    values.iter().map(|(k, v)| (k.to_string(), Val::Num(*v))).collect()
}

impl App {
    /// Do what the nearest part around `key` says about this. False: nobody has an answer.
    pub fn fire(&mut self, key: &str, t: Trigger, e: Record) -> bool {
        let Some(v) = self.desk.views.iter().find(|v| within(key, &v.key)) else { return false };
        let Some(s) = &v.scene else { return false };
        let Some((key, todo)) = answers(self.desk.live.skin(), s, key, t) else { return false };
        let who = Who {
            panel: s.panel,
            screen: s.screen,
            app: s.body.find(&key).and_then(|n| n.app),
            key,
            event: e,
        };
        let todo = todo.to_vec();
        self.run(&todo, &who);
        true
    }

    /// Only what this very part or panel says about it.
    pub fn fire_own(&mut self, key: &str, t: Trigger) {
        let skin = self.desk.live.skin();
        let found = self.desk.views.iter().find(|v| within(key, &v.key)).and_then(|v| v.scene.as_ref());
        if found.and_then(|s| answers(skin, s, key, t)).is_some_and(|a| a.0 == key) {
            self.fire(key, t, Record::new());
        }
    }

    pub fn run(&mut self, todo: &[Action], who: &Who) {
        self.desk.session.run(self.desk.live.skin(), todo, who, Instant::now());
        self.desk.changed = true;
        self.effects_now();
    }

    /// Do what reaches beyond the skin. Scripts are called here, and what they do can call others.
    pub fn effects_now(&mut self) {
        let mut left = MOST_CALLS;
        loop {
            let all = self.desk.session.effects();
            if all.is_empty() {
                return;
            }
            for e in all {
                // Whoever has to ask the person first knows what to do after a yes.
                self.leave.then.doing = Some(e.clone());
                self.effect(e, &mut left);
                self.leave.then.doing = None;
            }
        }
    }

    /// `left`: so many scripts may still be called.
    pub fn effect(&mut self, e: Effect, left: &mut usize) {
        match e {
            // One that is pinned to the bar and has no window.
            Effect::SwitchWindow(id) | Effect::ShowWindow(id) if is_program(id) => self.launch(id),
            Effect::SwitchWindow(id) => apps::toggle(id as isize),
            Effect::ShowWindow(id) => apps::show(id as isize),
            Effect::ChooseMany(panel, what) => self.choose_many(&panel, what),
            Effect::TypeIn(panel, part) => self.type_in_part(&panel, part),
            Effect::StopTyping => self.stop_typing(),
            Effect::Minimise(panel) => self.send_down(panel),
            Effect::Maximise(panel) => self.fill_screen(panel, None),
            Effect::Snap(panel, side) => self.snap_to(panel, side),
            Effect::Front(panel) => self.bring_up(panel),
            Effect::Launch(id) => self.launch(id),
            Effect::Press(id, button) => self.press_icon(id, button),
            Effect::Pin(id) => self.pin_program(id),
            Effect::PinToBar(id) => self.pin_to_bar(id),
            Effect::PickScreen(n) => self.pick_screen(n),
            Effect::Open { feed, place, file, more, how } => self.use_file(&feed, place, file, more, how),
            Effect::UseFound(id, how) => self.use_found(id, how),
            Effect::Change { feed, place, what } => self.change_files(&feed, place, what),
            Effect::UndoChange => self.undo_change(),
            Effect::Go { panel, feed, to, into } => self.go_to(panel, feed, to, into),
            Effect::InExplorer(feed, place) => self.in_explorer(&feed, &place),
            Effect::Another { window, at } => self.another(window, at),
            Effect::Answer(id, button) => self.answer(id, button),
            Effect::OpenSender(id) => self.open_sender(id),
            Effect::Dismiss(ids) => {
                self.dismiss(&ids);
                self.put_away(&ids);
                self.remove_clips(&ids);
            }
            Effect::AddItem { kind, text, day } => self.add_item(kind, &text, day.as_deref()),
            Effect::FinishItem(id) => self.finish_item(&id),
            Effect::RemoveItem(id) => self.remove_item(&id),
            Effect::UndoRemove => self.undo_remove(),
            Effect::ReadItems => self.read_items(),
            Effect::PutBack(id) => self.put_back_clip(id),
            Effect::PinClip(id) => self.pin_clip(id),
            Effect::ClearClips => self.clear_clips(),
            Effect::WindowsStart => self.windows_start(),
            Effect::ShowDesktop => crate::desktop::toggle(),
            Effect::NextLanguage => self.next_language(),
            Effect::TakeFolders => self.take_folders(),
            Effect::Visit(address) => self.visit(&address),
            Effect::Start(program) => self.start(&program),
            Effect::Control(order) => self.control(order),
            Effect::Mix(what) => self.mix(what),
            // The control panel has no script. The program itself answers.
            Effect::Run(order, who) if self.desk.own => self.orders.push((order, who)),
            Effect::Run(_, who) if *left == 0 => self.goes_round(&who),
            Effect::Run(function, who) => {
                *left -= 1;
                self.call(&function, who);
            }
        }
    }

    fn start(&mut self, program: &str) {
        // The skin was checked for this, but it costs nothing to be sure.
        if self.desk.live.skin().asks.programs.iter().any(|p| p == program) && self.allowed() {
            self.open(program);
        }
    }

    /// Start something that will show a window, and let that have the keyboard.
    pub fn open(&mut self, what: &str) {
        self.expect_window();
        if !self.desk.permits.start(what) {
            self.handover = None;
        }
    }

    /// A page that a window of Reshell itself has a button for. How much the skin on this desk has started just before
    /// does not count here: the person has clicked, and would see nothing happen.
    pub fn open_own(&mut self, page: &str) {
        self.expect_window();
        permit::launch(page.into());
    }

    /// Windows' own Start menu, also when the Windows key is ours. A hidden taskbar comes out with it.
    fn windows_start(&mut self) {
        // The panel that closes now would take the keyboard away from it again.
        self.desk.typing.before = None;
        reshell_winkey::open_start();
    }

    /// A button went down somewhere. Panels that want to know hear about it, unless it was on them or on
    /// something whose own click is about them: that would open again what this closes. A panel of another skin
    /// is somewhere else.
    pub fn click_anywhere(&mut self) {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let window = unsafe { WindowFromPoint(p) }.0 as isize;
        let on = self.desk.views.iter().find(|v| v.is_input(window) || v.sights.holds(window));
        let hit = on.and_then(|v| v.hit(p.x, p.y, Instant::now()).map(|n| (v, n.key.clone())));
        let about = hit.as_ref().and_then(|(v, key)| {
            let (_, todo) = answers(self.desk.live.skin(), v.scene.as_ref()?, key, Trigger::Click)?;
            Some(todo.to_vec())
        });
        let hit = hit.map(|h| h.1);
        self.outside(hit.as_deref(), &about.unwrap_or_default());
    }

    /// Tell the open panels that something else is in use now.
    pub fn outside(&mut self, hit: Option<&str>, about: &[Action]) {
        // Whoever changes a panel in the editor wants to see it, and has to click beside it.
        if self.editor.is_some() && !self.away {
            return;
        }
        let skin = self.desk.live.skin();
        let told: Vec<String> = self
            .desk
            .views
            .iter()
            .filter(|v| {
                self.desk.session.is_open(skin, v.panel)
                    && skin.panels[v.panel].on.get(Trigger::ClickOutside).is_some()
                    && !hit.is_some_and(|h| within(h, &v.key))
                    && !about.iter().any(|a| matches!(a, Action::Panel(_, p) if *p == v.panel))
            })
            .map(|v| v.key.clone())
            .collect();
        for key in told {
            self.fire(&key, Trigger::ClickOutside, Record::new());
        }
    }

    /// After each new picture: which timers run, and which watched values are different.
    pub fn follow_triggers(&mut self) {
        let skin = self.desk.live.skin();
        let open = |p: usize| self.desk.session.is_open(skin, p);
        let outside = |v: &crate::view::View| skin.panels[v.panel].on.get(Trigger::ClickOutside).is_some();
        self.desk.listens = self.desk.views.iter().any(|v| open(v.panel) && outside(v));
        if skin.ons().all(|o| o.timer.is_none() && o.change.is_none()) {
            self.desk.clock.timers.clear();
            self.desk.clock.values.clear();
            return;
        }
        let now = Instant::now();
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
        let (mut timers, mut values, mut news) = (BTreeMap::new(), BTreeMap::new(), vec![]);
        for v in self.desk.views.iter().filter(|v| v.shown() && !v.covered()) {
            let Some(s) = v.scene.as_ref().filter(|s| s.open) else { continue };
            s.body.walk(&mut |n| {
                let on = match n.part {
                    Some(p) => &skin.parts[p].on,
                    None if n.key == s.key => &skin.panels[s.panel].on,
                    None => return,
                };
                if let Some((every, _)) = &on.timer {
                    let first = now + Duration::from_secs_f32(*every);
                    timers
                        .insert(n.key.clone(), self.desk.clock.timers.get(&n.key).copied().unwrap_or(first));
                }
                if let Some((name, todo)) = &on.change {
                    let item = n.app.and_then(|id| world.entry(id));
                    let session = &self.desk.session;
                    let fed = session.fed_of(&skin.panels[s.panel].name);
                    let is = name.get(&Scope {
                        world: &world,
                        my: &session.my,
                        ask: &session.ask,
                        fed,
                        item,
                        more: 0,
                    });
                    if self.desk.clock.values.get(&n.key).is_some_and(|was| *was != is) {
                        let who = Who {
                            panel: s.panel,
                            screen: s.screen,
                            key: n.key.clone(),
                            app: n.app,
                            event: Record::from([("value".to_string(), is.clone())]),
                        };
                        news.push((who, todo.clone()));
                    }
                    values.insert(n.key.clone(), is);
                }
            });
        }
        (self.desk.clock.timers, self.desk.clock.values) = (timers, values);
        for (who, todo) in news {
            self.run(&todo, &who);
        }
    }

    /// Graphs take what they need of the values that are known now, and only those that somebody can see. When the next
    /// samples are due is part of [`reshell_skin::Session::next`].
    pub fn follow_graphs(&mut self) {
        let (skin, session) = (self.desk.live.skin(), &self.desk.session);
        let seen = |v: &&crate::view::View| {
            v.shown() && !v.covered() && !v.is_minimised() && session.is_open(skin, v.panel)
        };
        let mut seen: Vec<usize> = self.desk.views.iter().filter(seen).map(|v| v.panel).collect();
        seen.sort_unstable();
        seen.dedup();
        let world = World {
            data: &self.data,
            apps: &self.buttons,
            programs: &self.programs.list,
            tray: &self.tray_icons.list,
            active: self.active.map(|a| a as u64),
            pins: &self.bar.pins,
            notices: self.bar.notices(&self.desk),
            names: region::of(skin, self.names),
        };
        self.desk.changed |= self.desk.session.follow_graphs(skin, &seen, &world, Instant::now());
    }

    /// The shared timer went off.
    pub fn wake(&mut self) -> Result<()> {
        // A timer of Windows goes off again and again until it is stopped.
        self.stop(self.desk.timer());
        self.desk.clock.set = None;
        let now = Instant::now();
        let before = self.desk.session.next();
        if before.is_some_and(|t| t <= now) {
            self.desk.session.wake(self.desk.live.skin(), now);
            self.desk.changed = true;
            self.effects_now();
        }
        let due: Vec<String> =
            self.desk.clock.timers.iter().filter(|t| *t.1 <= now).map(|t| t.0.clone()).collect();
        for key in due {
            self.timer_of(&key, now);
        }
        let hits: Vec<_> = self.desk.clock.walls.extract_if(.., |w| w.0 <= now).collect();
        for (_, key, e) in hits {
            self.fire(&key, Trigger::Wall, e);
        }
        self.wake_scripts();
        Ok(())
    }

    fn timer_of(&mut self, key: &str, now: Instant) {
        let skin = self.desk.live.skin();
        let found = self.desk.views.iter().find(|v| within(key, &v.key)).and_then(|v| v.scene.as_ref());
        let Some((s, n)) = found.and_then(|s| Some((s, s.body.find(key)?))) else { return };
        let on = n.part.map_or(&skin.panels[s.panel].on, |p| &skin.parts[p].on);
        let Some((every, todo)) = on.timer.clone() else { return };
        // From now, so that sleeping for an hour does not make up for a thousand times.
        self.desk.clock.timers.insert(key.into(), now + Duration::from_secs_f32(every));
        let who = Who { panel: s.panel, screen: s.screen, key: key.into(), app: n.app, event: Record::new() };
        self.run(&todo, &who);
    }

    /// Set the shared timer to the next thing that waits, or stop it.
    pub fn schedule(&mut self) -> Result<()> {
        let now = Instant::now();
        let mut next: Vec<Instant> = self.desk.session.next().into_iter().collect();
        next.extend(self.desk.scripts.next());
        next.extend(self.desk.clock.timers.values().min());
        next.extend(self.desk.clock.walls.iter().map(|w| w.0).min());
        for v in &mut self.desk.views {
            next.extend(v.tick(now)?);
            // From now on it shares its glass.
            self.desk.changed |= std::mem::take(&mut v.grown);
        }
        if self.desk.changed {
            // Actions that keep causing each other go on with the next frame, and the rest gets its turn.
            next.push(now + Duration::from_millis(16));
        }
        let next = next.into_iter().min();
        if next == self.desk.clock.set {
            return Ok(());
        }
        self.desk.clock.set = next;
        match next {
            Some(t) => {
                // Rounded up, or it would go off just before.
                let ms = t.saturating_duration_since(now).as_micros().div_ceil(1000);
                self.timer(self.desk.timer(), ms.clamp(1, 0x7fff_ffff) as u32);
            }
            None => self.stop(self.desk.timer()),
        }
        Ok(())
    }
}
