//! What the tests share: one skin, and a script with a world around it.
#![allow(dead_code)]
use reshell_script::*;
use reshell_skin::*;
use std::time::{Duration, Instant};

pub const SKIN: &str = "[panel.bar]\nplace='top'\ncontent=['clock']\n[panel.today]\nopen=false\n\
    [part.clock]\ntext='x'\n";

pub struct Desk {
    pub skin: Skin,
    pub data: Data,
    pub apps: Vec<App>,
    pub my: Record,
    pub fed: Fed,
    pub now: Instant,
    pub machine: Option<Machine<u8>>,
    pub out: Outcome,
}

impl Desk {
    pub fn empty() -> Desk {
        let app = |id, title: &str| App {
            id,
            title: title.into(),
            minimised: id == 2,
            attention: id == 2,
            icon: None,
            screen: 7,
            used: 0,
        };
        Desk {
            skin: parse(SKIN).unwrap(),
            data: Data { time: LocalTime { hour: 9, ..Default::default() }, ..Default::default() },
            apps: vec![app(1, "One"), app(2, "Two")],
            my: Record::new(),
            fed: Fed::new(),
            now: Instant::now(),
            machine: None,
            out: Outcome::default(),
        }
    }
    pub fn start(&mut self, source: &str) -> Result<(), Problem> {
        let world = World { data: &self.data, apps: &self.apps, programs: &[], tray: &[], active: Some(1) };
        let given = Given { world: &world, my: &self.my, fed: &self.fed, seconds: 1.5 };
        let (m, out) = Machine::start("a.luau", source, &self.skin, &given, self.now, 0)?;
        self.machine = Some(m);
        self.keep(out);
        Ok(())
    }
    pub fn new(source: &str) -> Desk {
        let mut d = Desk::empty();
        d.start(source).unwrap_or_else(|p| panic!("{p}"));
        d
    }
    fn keep(&mut self, out: Outcome) {
        self.my.clone_from(&out.my);
        self.out = out;
    }
    pub fn call(&mut self, f: &str) -> Result<(), Problem> {
        self.call_with(f, &Record::new(), None)
    }
    pub fn call_with(&mut self, f: &str, e: &Record, item: Option<&Record>) -> Result<(), Problem> {
        let world = World { data: &self.data, apps: &self.apps, programs: &[], tray: &[], active: Some(1) };
        let given = Given { world: &world, my: &self.my, fed: &self.fed, seconds: 2.0 };
        let out = self.machine.as_mut().unwrap().call(f, e, item, &given, self.now, 7)?;
        self.keep(out);
        Ok(())
    }
    /// Let time pass. Gives what the function that was due had been given to remember.
    pub fn wait(&mut self, ms: u64) -> Option<u8> {
        self.now += Duration::from_millis(ms);
        let world = World { data: &self.data, apps: &self.apps, programs: &[], tray: &[], active: Some(1) };
        let given = Given { world: &world, my: &self.my, fed: &self.fed, seconds: 3.0 };
        let (from, out) = self.machine.as_mut().unwrap().wake(&given, self.now)?.unwrap();
        self.keep(out);
        Some(from)
    }
    pub fn num(&self, name: &str) -> f64 {
        self.my.get(name).and_then(Val::number).unwrap_or(f64::NAN)
    }
}

/// The problem that this script ends with.
pub fn fault(source: &str) -> Problem {
    Desk::empty().start(source).expect_err(source)
}
