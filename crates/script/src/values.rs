//! Between the values of a skin and those of a script. What comes out of a script is checked and limited:
//! numbers that are numbers, text that is text, and lists that end.
use mlua::{Error, Lua, Result, Table, Value};
use reshell_skin::{Record, Val};

const MOST_NAMES: usize = 500;
const MOST_ENTRIES: usize = 500;
const MOST_FIELDS: usize = 40;
/// Characters in one text.
const MOST_TEXT: usize = 5000;

pub fn to_lua(lua: &Lua, v: &Val) -> Result<Value> {
    Ok(match v {
        Val::Nothing => Value::Nil,
        Val::Flag(b) => Value::Boolean(*b),
        Val::Num(n) => Value::Number(*n),
        Val::Text(t) => Value::String(lua.create_string(t)?),
        // A script can see that there is one, and no more.
        Val::Picture(..) => Value::Boolean(true),
        Val::List(l) => {
            let out = lua.create_table_with_capacity(l.len(), 0)?;
            for r in l {
                out.raw_push(table(lua, r)?)?;
            }
            Value::Table(out)
        }
    })
}

pub fn table(lua: &Lua, r: &Record) -> Result<Table> {
    let out = lua.create_table()?;
    for (name, v) in r {
        out.raw_set(name.as_str(), to_lua(lua, v)?)?;
    }
    Ok(out)
}

fn wrong(what: &str, more: &str) -> Error {
    Error::runtime(format!("{what} {more}"))
}

/// All of `my`.
pub fn record(my: &Table) -> Result<Record> {
    let mut out = Record::new();
    for (name, v) in fields(my, "my", MOST_NAMES)? {
        let what = format!("my.{name}");
        let v = match v {
            Value::Table(t) => Val::List(list(&t, &what)?),
            v => plain(v, &what)?,
        };
        out.insert(name, v);
    }
    Ok(out)
}

fn fields(t: &Table, what: &str, most: usize) -> Result<Vec<(String, Value)>> {
    let mut out = vec![];
    for pair in t.pairs::<Value, Value>() {
        let (name, v) = pair?;
        let name = match name {
            Value::String(s) => s.to_string_lossy(),
            _ => return Err(wrong(what, "can only hold values with a name, such as my.count = 1")),
        };
        if name.is_empty() || name.len() > 100 || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(wrong(what, "has a name in it that is not made of letters, digits and _"));
        }
        if out.len() == most {
            return Err(wrong(what, &format!("holds more than {most} values")));
        }
        out.push((name, v));
    }
    Ok(out)
}

fn list(t: &Table, what: &str) -> Result<Vec<Record>> {
    let n = t.raw_len();
    if n > MOST_ENTRIES {
        return Err(wrong(what, &format!("has more than {MOST_ENTRIES} entries")));
    }
    let entries = "must be a list of entries, such as { { text = \"one\" }, { text = \"two\" } }. \
                   Keep anything else in a local variable";
    if n == 0 && t.pairs::<Value, Value>().next().is_some() {
        return Err(wrong(what, entries));
    }
    let mut out = vec![];
    for i in 1..=n {
        let what = format!("{what}[{i}]");
        let e = match t.raw_get(i)? {
            Value::Table(e) => e,
            // The short way to write it, as in the skin file.
            v @ Value::String(_) => {
                out.push(Record::from([("text".into(), plain(v, &what)?)]));
                continue;
            }
            _ => return Err(wrong(&what, "is not an entry with values, such as { text = \"one\" }")),
        };
        let mut r = Record::new();
        for (name, v) in fields(&e, &what, MOST_FIELDS)? {
            let v = plain(v, &format!("{what}.{name}"))?;
            r.insert(name, v);
        }
        out.push(r);
    }
    Ok(out)
}

fn plain(v: Value, what: &str) -> Result<Val> {
    Ok(match v {
        Value::Nil => Val::Nothing,
        Value::Boolean(b) => Val::Flag(b),
        Value::Integer(n) => Val::Num(n as f64),
        Value::Number(n) if n.is_finite() => Val::Num(n),
        Value::Number(_) => {
            return Err(wrong(what, "is not a number that can be shown. Was something divided by zero?"));
        }
        // Counted in bytes first, so that a huge text is not even read.
        Value::String(s) if s.as_bytes().len() <= 4 * MOST_TEXT => {
            let t = s.to_string_lossy();
            if t.chars().count() > MOST_TEXT {
                return Err(wrong(what, &format!("is longer than {MOST_TEXT} letters")));
            }
            Val::Text(t)
        }
        Value::String(_) => return Err(wrong(what, &format!("is longer than {MOST_TEXT} letters"))),
        v => {
            let more = format!("cannot be a {}. Use a number, text, true or false, or a list", v.type_name());
            return Err(wrong(what, &more));
        }
    })
}
