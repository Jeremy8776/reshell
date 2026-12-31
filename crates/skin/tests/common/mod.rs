//! What the tests share. Letters are 10 wide and lines 20 high.
#![allow(dead_code)]
use reshell_skin::*;

pub struct Tens;
impl Measure for Tens {
    fn line(&self, text: &str, _: f32, _: u16) -> (f32, f32) {
        (text.chars().count() as f32 * 10.0, 20.0)
    }
}

pub const AREA: Area = Area { id: 7, size: (1000.0, 600.0) };

pub fn apps(n: u64) -> Vec<App> {
    (1..=n)
        .map(|id| App {
            id,
            title: format!("Window {id}"),
            minimised: false,
            attention: false,
            icon: Some(0),
            screen: 7,
            used: 0,
        })
        .collect()
}

/// A skin with everything that is going on around it.
pub struct Desk {
    pub skin: Skin,
    pub session: Session,
    pub data: Data,
    /// `None`: English.
    pub names: Option<DayNames>,
    pub apps: Vec<App>,
    pub programs: Vec<Program>,
    pub tray: Vec<TrayIcon>,
    pub active: Option<u64>,
    pub pins: Vec<Pin>,
    pub notices: std::collections::BTreeMap<u64, u32>,
    pub area: Area,
}

impl Desk {
    pub fn new(src: &str) -> Desk {
        let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let mut session = Session::default();
        session.adopt(&skin);
        let data = Data {
            cpu: Some(50),
            memory: Some(Memory { used: 1, total: 4 }),
            time: LocalTime { hour: 9, ..Default::default() },
            ..Default::default()
        };
        Desk {
            skin,
            session,
            data,
            names: None,
            apps: vec![],
            programs: vec![],
            tray: vec![],
            active: None,
            pins: vec![],
            notices: Default::default(),
            area: AREA,
        }
    }
    pub fn scenes(&self) -> Vec<Scene> {
        let world = World {
            data: &self.data,
            names: self.names.as_ref().unwrap_or(DayNames::english()),
            apps: &self.apps,
            programs: &self.programs,
            tray: &self.tray,
            active: self.active,
            pins: &self.pins,
            notices: &self.notices,
        };
        let stage = Stage { skin: &self.skin, session: &self.session, world: &world, m: &Tens };
        let mut out = vec![];
        for (panel, _) in seats(&self.skin, &self.session, &[Seat { id: 7, primary: true }]) {
            out.push(stage.build(panel, self.area, &out));
        }
        out
    }
    pub fn scene(&self, panel: &str) -> Scene {
        let i = self.skin.panel(panel).unwrap();
        self.scenes().into_iter().find(|s| s.panel == i).unwrap()
    }
    pub fn node(&self, key: &str) -> Node {
        let panel = key.split('@').next().unwrap();
        let s = self.scene(panel);
        s.body.find(key).unwrap_or_else(|| panic!("no {key} in {:#?}", keys(&s))).clone()
    }
    pub fn mouse(&mut self, key: &str) {
        let r = self.node(key).touch;
        self.session.hover = Some(key.into());
        self.session.mouse = (r.cx(), r.cy());
    }
    /// What a click on this does.
    pub fn trigger(&mut self, key: &str, t: Trigger, now: std::time::Instant) -> bool {
        let s = self.scene(key.split('@').next().unwrap());
        let Some((key, todo)) = answers(&self.skin, &s, key, t) else { return false };
        let app = s.body.find(&key).and_then(|n| n.app);
        let who = Who { panel: s.panel, screen: s.screen, key, app, event: Record::new() };
        self.session.run(&self.skin, todo, &who, now);
        true
    }
}

pub fn keys(s: &Scene) -> Vec<String> {
    let mut out = vec![];
    s.body.walk(&mut |n| out.push(n.key.clone()));
    out
}
