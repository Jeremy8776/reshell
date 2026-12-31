//! Everything within a script's reach: `data`, `my`, and functions that write down what the script wants.
//! None of them does anything itself, and all of them are quick, because Luau cannot stop them halfway.
use crate::{Given, sources};
use mlua::{Error, Function, Lua, Result, Table, Value, Variadic};
use reshell_skin::{Action, LATER_DATA, Needs, SCRIPT_DATA, Skin, Switch, did_you_mean, state_name};
use std::cell::RefCell;
use std::rc::Rc;

/// Functions that wait for their time.
const MOST_WAITING: usize = 100;
/// In one call.
const MOST_ACTIONS: usize = 200;
const MOST_LINES: usize = 20;
const MOST_IN_LINE: usize = 500;
/// Milliseconds. A script that calls itself more often than the screen changes only makes heat.
const SHORTEST: f64 = 10.0;
const LONGEST: f64 = 86_400_000.0;

/// What a script can load code with, or what tells it more about the machine than it needs.
const REMOVED: [&str; 7] =
    ["loadstring", "require", "collectgarbage", "gcinfo", "getfenv", "setfenv", "newproxy"];

/// Where the functions put what the script wants, and the names it may use.
pub struct Desk {
    panels: Vec<String>,
    parts: Vec<String>,
    waiting: usize,
    pub todo: Vec<Action>,
    pub after: Vec<(f64, Function)>,
    pub said: Vec<String>,
}

impl Desk {
    pub fn new(skin: &Skin) -> Desk {
        Desk {
            panels: skin.panels.iter().map(|p| p.name.clone()).collect(),
            parts: skin.parts.iter().map(|p| p.name.clone()).collect(),
            waiting: 0,
            todo: vec![],
            after: vec![],
            said: vec![],
        }
    }
    /// `waiting`: how many functions wait already.
    pub fn clear(&mut self, waiting: usize) {
        self.waiting = waiting;
        (self.todo, self.after, self.said) = Default::default();
    }

    fn add(&mut self, a: Action) -> Result<()> {
        if self.todo.len() == MOST_ACTIONS {
            return Err(Error::runtime(format!("The script did more than {MOST_ACTIONS} things at once")));
        }
        self.todo.push(a);
        Ok(())
    }
    fn panel(&mut self, s: Switch, name: &str) -> Result<()> {
        let Some(i) = self.panels.iter().position(|p| p == name) else {
            let hint = did_you_mean(name, self.panels.iter().map(String::as_str));
            return Err(Error::runtime(format!("There is no panel called \"{name}\"{hint}")));
        };
        self.add(Action::Panel(s, i))
    }
    fn state(&mut self, s: Switch, name: &str) -> Result<()> {
        let (of, state) = state_name(name).map_err(Error::runtime)?;
        if let Some(of) = &of {
            let all = || self.panels.iter().chain(&self.parts).map(String::as_str);
            if !all().any(|n| n == of) {
                let hint = did_you_mean(of, all());
                return Err(Error::runtime(format!("There is no panel or part called \"{of}\"{hint}")));
            }
        }
        self.add(Action::State(s, of, state))
    }
}

type Shared = Rc<RefCell<Desk>>;

pub fn text(v: &Value, what: &str) -> Result<String> {
    match v {
        Value::String(s) => Ok(s.to_string_lossy()),
        v => Err(Error::runtime(format!("{what} in quotes is missing here, not {}", v.type_name()))),
    }
}

/// Set up the names that a script finds. `feeds`: the sources of the skin that it names.
pub fn prepare(lua: &Lua, desk: &Shared, skin: &Skin, feeds: &[String]) -> Result<()> {
    let g = lua.globals();
    for name in REMOVED {
        g.raw_set(name, Value::Nil)?;
    }
    for (name, s) in [("open", Switch::On), ("close", Switch::Off), ("toggle", Switch::Flip)] {
        let desk = desk.clone();
        let f = move |_: &Lua, v: Value| desk.borrow_mut().panel(s, &text(&v, "The name of a panel")?);
        g.raw_set(name, lua.create_function(f)?)?;
    }
    for (name, s) in [("set", Switch::On), ("clear", Switch::Off), ("flip", Switch::Flip)] {
        let desk = desk.clone();
        let f = move |_: &Lua, v: Value| desk.borrow_mut().state(s, &text(&v, "The name of a state")?);
        g.raw_set(name, lua.create_function(f)?)?;
    }
    let to = desk.clone();
    let after = move |_: &Lua, (ms, f): (Value, Value)| {
        let ms = ms.as_f64().or(ms.as_integer().map(|n| n as f64)).filter(|n| n.is_finite());
        let (Some(ms), Value::Function(f)) = (ms, f) else {
            return Err(Error::runtime("after is written as after(500, function() ... end)"));
        };
        let mut d = to.borrow_mut();
        if d.waiting + d.after.len() >= MOST_WAITING {
            return Err(Error::runtime(format!("More than {MOST_WAITING} functions wait with after")));
        }
        d.after.push((ms.clamp(SHORTEST, LONGEST), f));
        Ok(())
    };
    g.raw_set("after", lua.create_function(after)?)?;
    let to = desk.clone();
    let print = move |_: &Lua, all: Variadic<Value>| {
        if to.borrow().said.len() < MOST_LINES {
            let words: Vec<String> = all.iter().take(20).map(said).collect();
            to.borrow_mut().said.push(words.join(" ").chars().take(MOST_IN_LINE).collect());
        }
        Ok(())
    };
    g.raw_set("print", lua.create_function(print)?)?;

    // A name that `data` does not know is a typo. A reading that is not there yet is nil.
    let look = lua.create_table()?;
    let all: Vec<String> = skin.feeds.iter().map(|f| f.name.clone()).collect();
    let index = move |_: &Lua, (_, name): (Value, Value)| unknown(&name, &all);
    look.raw_set("__index", lua.create_function(index)?)?;
    lua.set_named_registry_value("data", look)?;
    sources::prepare(lua, skin, feeds)
}

fn unknown(name: &Value, feeds: &[String]) -> Result<Value> {
    let name = text(name, "The name of a value")?;
    if SCRIPT_DATA.contains(&name.as_str()) {
        return Ok(Value::Nil);
    }
    // Before the later names, which a source can have too.
    if feeds.contains(&name) {
        // Only sources whose name stands in the script are read, or a script would have to run before anybody knows.
        return Err(Error::runtime(format!("Write data.{name} out in the script, or it is not read")));
    }
    if LATER_DATA.contains(&name.as_str()) {
        return Ok(Value::Nil);
    }
    let own = SCRIPT_DATA.into_iter().chain(LATER_DATA);
    let hint = did_you_mean(&name, own.chain(feeds.iter().map(String::as_str)));
    Err(Error::runtime(format!("There is no data.{name}{hint}")))
}

/// Never asks the script how to write one of its tables, which could be another way to go on for ever.
fn said(v: &Value) -> String {
    match v {
        Value::Nil => "nil".into(),
        Value::Boolean(b) => b.to_string(),
        Value::Integer(n) => n.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            String::from_utf8_lossy(&s.as_bytes()[..s.as_bytes().len().min(MOST_IN_LINE)]).into()
        }
        v => format!("({})", v.type_name()),
    }
}

/// Fresh readings under the name `data`, which the script can look at but not change.
/// `asks`: what this skin and this script say that they read. Who the person is and where is only there for whoever names it: the
/// person is asked by that, and another skin may have had it read.
pub fn set_data(lua: &Lua, given: &Given, feeds: &[String], asks: &Needs) -> Result<()> {
    let (d, t) = (given.world.data, given.world.data.time);
    let data = lua.create_table()?;
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    if let Some(n) = d.cpu {
        data.raw_set("cpu", n)?;
    }
    if let Some(m) = d.memory {
        data.raw_set("memory", m.percent())?;
        data.raw_set("memory_used", gb(m.used))?;
        data.raw_set("memory_free", gb(m.total.saturating_sub(m.used)))?;
        data.raw_set("memory_total", gb(m.total))?;
    }
    let c = &d.controls;
    data.raw_set("volume", c.volume)?;
    data.raw_set("muted", c.muted)?;
    data.raw_set("sound_output", c.output.as_deref())?;
    data.raw_set("battery", c.energy.battery)?;
    data.raw_set("battery_charging", c.energy.charging)?;
    data.raw_set("battery_left", c.energy.left)?;
    data.raw_set("power_plugged", c.energy.plugged)?;
    data.raw_set("power_mode", c.energy.mode)?;
    data.raw_set("brightness", c.brightness)?;
    data.raw_set("brightness_screen", c.lit.as_deref())?;
    data.raw_set("network", c.network.as_ref().map(|n| n.name.as_str()))?;
    data.raw_set("network_kind", c.network.as_ref().map(|n| n.kind))?;
    let address = asks.address.then_some(&c.address);
    data.raw_set("network_address", address.and_then(|a| a.v4.as_deref()))?;
    data.raw_set("network_address6", address.and_then(|a| a.v6.as_deref()))?;
    data.raw_set("wifi", c.wifi)?;
    data.raw_set("bluetooth", c.bluetooth)?;
    data.raw_set("language", d.language.as_ref().map(|l| l.short.as_str()))?;
    data.raw_set("language_name", d.language.as_ref().map(|l| l.name.as_str()))?;
    data.raw_set("uptime", d.uptime)?;
    let who = d.identity.as_ref().filter(|_| asks.identity);
    data.raw_set("computer", who.map(|i| i.computer.as_str()))?;
    data.raw_set("user", who.map(|i| i.user.as_str()))?;
    let clock = [
        ("year", t.year),
        ("month", t.month),
        ("day", t.day),
        ("weekday", t.weekday),
        ("hour", t.hour),
        ("minute", t.minute),
        ("second", t.second),
        ("week_first", d.week_first.unwrap_or(1)),
    ];
    for (name, n) in clock {
        data.raw_set(name, n)?;
    }
    data.raw_set("seconds", given.seconds)?;
    let apps = lua.create_table()?;
    for a in given.world.apps {
        let one = lua.create_table()?;
        one.raw_set("id", a.id.to_string())?;
        one.raw_set("title", a.title.as_str())?;
        one.raw_set("minimised", a.minimised)?;
        one.raw_set("attention", a.attention)?;
        one.raw_set("active", given.world.active == Some(a.id))?;
        one.set_readonly(true);
        apps.raw_push(one)?;
    }
    apps.set_readonly(true);
    data.raw_set("apps", apps)?;
    sources::set(lua, &data, given, feeds)?;
    data.set_metatable(Some(lua.named_registry_value::<Table>("data")?))?;
    data.set_readonly(true);
    lua.globals().raw_set("data", data)
}
