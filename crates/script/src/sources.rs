//! The sources of the skin as a script sees them: `data.song.title`, and `data.song[1].title` for one that gives a
//! list. Like the rest of `data` they are copies that cannot be changed.
use crate::reach::text;
use crate::{Given, values};
use mlua::{Error, Lua, Result, Table, Value};
use reshell_skin::{Answer, STATES, Skin, did_you_mean, steps_of};

/// A script gets a copy of every entry with each call, so of a list with more it gets the first ones. `count` still says
/// how many there are.
pub const MOST_GIVEN: usize = 2000;

/// Where the table is kept that notices spelling mistakes.
fn kept(name: &str) -> String {
    format!("data.{name}")
}

pub fn prepare(lua: &Lua, skin: &Skin, feeds: &[String]) -> Result<()> {
    for feed in skin.feeds.iter().filter(|f| feeds.contains(&f.name)) {
        let (name, known) = (feed.name.clone(), feed.from.values().into_iter().map(String::from));
        let known: Vec<String> = known.collect();
        let index = move |_: &Lua, (_, field): (Value, Value)| {
            // Past the end of the list, or something that is not there now.
            if field.is_number() || field.is_integer() {
                return Ok(Value::Nil);
            }
            let field = text(&field, "The name of a value")?;
            let all = || known.iter().map(String::as_str).chain(STATES);
            if all().any(|k| k == field) {
                return Ok(Value::Nil);
            }
            let hint = did_you_mean(&field, all());
            Err(Error::runtime(format!("There is no data.{name}.{field}{hint}")))
        };
        let look = lua.create_table()?;
        look.raw_set("__index", lua.create_function(index)?)?;
        look.set_readonly(true);
        lua.set_named_registry_value(&kept(&feed.name), look)?;
    }
    Ok(())
}

pub fn set(lua: &Lua, data: &Table, given: &Given, feeds: &[String]) -> Result<()> {
    for name in feeds {
        let none = Answer::default();
        let answer = given.fed.get(name).map_or(&none, |a| a);
        let says = values::table(lua, &answer.values)?;
        // Whether the panel can go back in this folder. That is no part of the answer.
        for (field, v) in steps_of(given.fed, name).into_iter().flatten() {
            says.raw_set(field.as_str(), values::to_lua(lua, v)?)?;
        }
        for state in STATES {
            says.raw_set(state, values::to_lua(lua, &answer.get(state))?)?;
        }
        says.set_metatable(Some(lua.named_registry_value::<Table>(&kept(name))?))?;
        says.set_readonly(true);
        // The entries lie in a table of their own, so that a loop goes over them and nothing else.
        let out = lua.create_table()?;
        for entry in answer.list.iter().take(MOST_GIVEN) {
            let one = values::table(lua, entry)?;
            one.set_readonly(true);
            out.raw_push(one)?;
        }
        let behind = lua.create_table()?;
        behind.raw_set("__index", says)?;
        behind.set_readonly(true);
        out.set_metatable(Some(behind))?;
        out.set_readonly(true);
        data.raw_set(name.as_str(), out)?;
    }
    Ok(())
}
