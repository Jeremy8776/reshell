//! Runs the script of a panel: Luau, with nothing in reach but `data`, `my` and a few functions.
//!
//! People download skins, so a script is treated as if it meant harm. It gets no files, programs, network
//! or clock, a limited time for each call and a limited amount of memory. It never holds anything of the
//! program: data goes in as copies, and what it wants comes out as a list of actions for the program to do.
//!
//! Any fault ends a script. The caller drops its [`Machine`] and shows the [`Problem`]; a machine that has
//! failed must not be used again, because its script may have stopped halfway.
mod fault;
mod guard;
mod reach;
mod sources;
mod values;

pub use fault::missing;
use fault::problem;
use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value, VmState};
use reach::Desk;
use reshell_skin::{Action, ClockStep, Fed, Needs, Problem, Record, Skin, World};
pub use sources::MOST_GIVEN;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// For each call. Everything else waits meanwhile, so it has to be short.
pub const MOST_TIME: Duration = Duration::from_millis(50);
/// For each panel, in bytes.
pub const MOST_MEMORY: usize = 16 * 1024 * 1024;

/// What a script gets to see. All of it is copied.
pub struct Given<'a> {
    pub world: &'a World<'a>,
    pub my: &'a Record,
    /// What the sources of the skin said.
    pub fed: &'a Fed,
    /// Seconds since the program started, for measuring time.
    pub seconds: f64,
}

/// What a script wants after one call.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// All of `my`, as it is now.
    pub my: Record,
    /// Only opens and closes panels and switches states.
    pub todo: Vec<Action>,
    /// What it printed.
    pub said: Vec<String>,
}

/// One running script. `T` is whatever the caller wants to know again when something that waited is done.
pub struct Machine<T> {
    lua: Lua,
    file: String,
    /// The sources of the skin that the script names. It gets no others.
    feeds: Vec<String>,
    my: Table,
    /// What `my` held when the script last let go of it. Only differences are handed in again, so tables
    /// that the script keeps hold of stay the same ones.
    /// What the skin and this script say that they read.
    asks: Needs,
    last: Record,
    ends: Rc<Cell<Instant>>,
    desk: Rc<RefCell<Desk>>,
    waiting: Vec<(Instant, Function, T)>,
}

/// Look for mistakes in the way it is written, without running it.
pub fn check(file: &str, source: &str) -> Result<(), Problem> {
    let lua = Lua::new_with(StdLib::NONE, LuaOptions::default()).map_err(|e| problem(file, &e))?;
    load(&lua, file, source).map(|_| ()).map_err(|e| problem(file, &e))
}

fn load(lua: &Lua, file: &str, source: &str) -> mlua::Result<Function> {
    // The sign keeps Luau from writing the name as a piece of source.
    lua.load(source).set_name(format!("={file}")).set_mode(mlua::chunk::ChunkMode::Text).into_function()
}

fn words(source: &str) -> impl Iterator<Item = &str> {
    source.split(|c: char| !c.is_alphanumeric() && c != '_')
}

/// Whether a script has this word in it. So a source of the skin that it never names is not read for it.
pub fn mentions(source: &str, word: &str) -> bool {
    words(source).any(|w| w == word)
}

/// The readings from the system that a script asks for. Only the words count, so a comment can ask too;
/// that costs one reading more and does no harm. `user` and `computer` are such common words that `data` has to stand before
/// them: a skin that goes online has to say what it sees, and would say too much.
pub fn needs(source: &str) -> Needs {
    let mut n = Needs::default();
    let mut before = "";
    for word in words(source) {
        n.identity |= before == "data" && ["user", "computer"].contains(&word);
        before = word;
        n.cpu |= word == "cpu";
        n.memory |= word == "memory" || word.starts_with("memory_");
        n.sound |= word == "volume" || word == "muted" || word == "sound_output";
        n.energy |= word.starts_with("battery") || word == "power_plugged" || word == "power_mode";
        n.brightness |= word == "brightness" || word == "brightness_screen";
        n.network |= word == "network" || word == "network_kind";
        n.language |= word == "language" || word == "language_name";
        n.address |= word == "network_address" || word == "network_address6";
        n.uptime |= word == "uptime";
        n.left |= word == "battery_left";
        n.radios |= word == "wifi" || word == "bluetooth";
    }
    if n.uptime || n.left {
        // They go on with the clock.
        n.clock = Some(ClockStep::Minute);
    }
    n
}

impl<T: Clone> Machine<T> {
    /// Run the script from top to bottom. That gives `my` its first values and makes its functions.
    pub fn start(
        file: &str,
        source: &str,
        skin: &Skin,
        given: &Given,
        now: Instant,
        from: T,
    ) -> Result<(Machine<T>, Outcome), Problem> {
        let fail = |e: mlua::Error| problem(file, &e);
        let mut m = Machine::empty(file, source, skin).map_err(fail)?;
        let main = load(&m.lua, file, source).map_err(fail)?;
        let out = m.run(&main, (), given, now, from)?;
        Ok((m, out))
    }

    fn empty(file: &str, source: &str, skin: &Skin) -> mlua::Result<Machine<T>> {
        let libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::BIT | StdLib::UTF8;
        let lua = Lua::new_with(libs, LuaOptions::default())?;
        lua.set_memory_limit(MOST_MEMORY)?;
        let ends = Rc::new(Cell::new(Instant::now() + MOST_TIME));
        let until = ends.clone();
        let name = file.to_string();
        // It goes on failing after the time is up, so catching the first failure does not help.
        lua.set_interrupt(move |lua| {
            if Instant::now() < until.get() {
                return Ok(VmState::Continue);
            }
            Err(mlua::Error::runtime(fault::too_long(lua, &name)))
        });
        let desk = Rc::new(RefCell::new(Desk::new(skin)));
        let feeds =
            skin.feeds.iter().map(|f| f.name.clone()).filter(|n| mentions(source, n)).collect::<Vec<_>>();
        guard::prepare(&lua)?;
        reach::prepare(&lua, &desk, skin, &feeds)?;
        // From here on the script's own names lie in a layer above, and nothing below can be changed.
        lua.sandbox(true)?;
        // Only now, because the sandbox locks every table it finds.
        let my = lua.create_table()?;
        lua.globals().raw_set("my", &my)?;
        let mut asks = skin.needs();
        asks.add(needs(source));
        let (file, last) = (file.into(), Record::new());
        Ok(Machine { lua, file, feeds, my, asks, last, ends, desk, waiting: vec![] })
    }

    /// Whether the script has a function with this name.
    pub fn has(&self, function: &str) -> bool {
        matches!(self.lua.globals().get(function), Ok(Value::Function(_)))
    }

    /// Call a function of the script. `item` is the entry of a list that this is about.
    pub fn call(
        &mut self,
        function: &str,
        event: &Record,
        item: Option<&Record>,
        given: &Given,
        now: Instant,
        from: T,
    ) -> Result<Outcome, Problem> {
        let Ok(Value::Function(f)) = self.lua.globals().get(function) else {
            return Err(fault::missing(&self.file, function));
        };
        let event = values::table(&self.lua, event).and_then(|t| {
            if let Some(i) = item {
                t.raw_set("item", values::table(&self.lua, i)?)?;
            }
            Ok(t)
        });
        let event = event.map_err(|e| problem(&self.file, &e))?;
        self.run(&f, event, given, now, from)
    }

    /// When the next function given to `after` is due.
    pub fn next(&self) -> Option<Instant> {
        self.waiting.iter().map(|w| w.0).min()
    }

    /// Call the one that has been due for longest. `None` when there is none.
    pub fn wake(&mut self, given: &Given, now: Instant) -> Option<Result<(T, Outcome), Problem>> {
        let first = self.waiting.iter().enumerate().filter(|w| w.1.0 <= now).min_by_key(|w| w.1.0)?.0;
        let (_, f, from) = self.waiting.remove(first);
        Some(self.run(&f, (), given, now, from.clone()).map(|o| (from, o)))
    }

    fn run(
        &mut self,
        f: &Function,
        with: impl mlua::IntoLuaMulti,
        given: &Given,
        now: Instant,
        from: T,
    ) -> Result<Outcome, Problem> {
        self.desk.borrow_mut().clear(self.waiting.len());
        self.ends.set(Instant::now() + MOST_TIME);
        let done = self
            .hand_in(given)
            .and_then(|_| f.call::<()>(with))
            .and_then(|_| self.take_out())
            .map_err(|e| problem(&self.file, &e))?;
        let mut desk = self.desk.borrow_mut();
        for (ms, f) in desk.after.drain(..) {
            self.waiting.push((now + Duration::from_secs_f64(ms / 1000.0), f, from.clone()));
        }
        self.last.clone_from(&done);
        Ok(Outcome { my: done, todo: std::mem::take(&mut desk.todo), said: std::mem::take(&mut desk.said) })
    }

    fn hand_in(&mut self, given: &Given) -> mlua::Result<()> {
        reach::set_data(&self.lua, given, &self.feeds, &self.asks)?;
        for name in self.last.keys().filter(|n| !given.my.contains_key(*n)) {
            self.my.raw_set(name.as_str(), Value::Nil)?;
        }
        for (name, v) in given.my.iter().filter(|(n, v)| self.last.get(*n) != Some(*v)) {
            self.my.raw_set(name.as_str(), values::to_lua(&self.lua, v)?)?;
        }
        Ok(())
    }

    fn take_out(&self) -> mlua::Result<Record> {
        // `my = {}` makes another table that nobody would ever look at.
        match self.lua.globals().get("my")? {
            Value::Table(t) if t.to_pointer() == self.my.to_pointer() => values::record(&self.my),
            _ => Err(mlua::Error::runtime("my itself cannot be replaced. Write my.name = and a value")),
        }
    }
}
