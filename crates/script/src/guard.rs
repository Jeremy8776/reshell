//! Keeps the functions of Luau's own libraries to the time a call may take.
//!
//! Luau looks at the clock between the steps of a script, but hardly ever inside a library function, and some of
//! those can be made to work for minutes. So every function of `string`, `table` and `utf8` gets one of ours in front.
//! It looks at the clock first, which also ends a function that keeps calling another, as `table.sort` does. Those that
//! can take long by themselves get more:
//! - `find` and `split` search big texts here, with a look at the clock on the way.
//! - The functions with a pattern refuse a huge `[ ]` on a huge text.
//! - `sort` looks at the clock with every two long texts, and `move` passes over gaps itself.
//!
//! The function of Luau runs in the place of ours, on the same arguments. So its results and its messages, with file
//! and line, are the ones it always had.
//!
//! An error of Luau leaves these functions without cleaning up. Nothing in them may own memory.
use mlua::ffi::{self, lua_State};
use mlua::{Function, Lua, Result, Table, Value};
use std::ffi::{CString, c_char, c_int};

/// Bytes or entries to go through between two looks at the clock. Around a millisecond at the most.
const STEP: usize = 1 << 20;
/// Letters of a text times letters between `[` and `]`. Luau compares them all without a look at the clock.
const MOST_SET: usize = 1 << 24;
/// So many gaps cost `table.move` nothing worth mentioning.
const FEW: c_int = 32;
/// Over a longer range Luau goes through the entries instead of the numbers. No table has half as many places.
const LONG_RANGE: i64 = 1 << 22;

/// Put ours in front of the libraries. To be done before the sandbox locks them.
pub fn prepare(lua: &Lua) -> Result<()> {
    let g = lua.globals();
    for library in ["string", "table", "utf8"] {
        let t: Table = g.raw_get(library)?;
        let all: Vec<(String, Value)> = t.pairs().collect::<Result<_>>()?;
        for (name, v) in all {
            let Value::Function(f) = v else { continue };
            let ours = match (library, name.as_str()) {
                ("string", "find") => find,
                ("string", "split") => split,
                ("string", "match" | "gmatch" | "gsub") => pattern,
                ("table", "sort") => sort,
                ("table", "move") => shift,
                _ => any,
            };
            t.raw_set(name.as_str(), before(lua, &name, ours, f)?)?;
        }
    }
    // The same function under its old name.
    g.raw_set("unpack", g.raw_get::<Table>("table")?.raw_get::<Value>("unpack")?)
}

fn before(lua: &Lua, name: &str, ours: ffi::lua_CFunction, luaus: Function) -> Result<Function> {
    let name = CString::new(name).map_err(mlua::Error::external)?;
    // SAFETY: the one argument, the function of Luau, is on the stack and becomes the upvalue. Luau copies the name.
    unsafe { lua.exec_raw(luaus, |l| ffi::lua_pushcclosurek(l, ours, name.as_ptr(), 1, None)) }
}

// SAFETY, for everything below: Luau calls these with a valid state, their arguments on the stack and its own
// function as the upvalue. Texts stay where they are as long as they are on the stack.

/// Do what the function of Luau does, in its place.
unsafe fn luaus(l: *mut lua_State) -> c_int {
    unsafe { ffi::lua_tocfunction(l, ffi::lua_upvalueindex(1)).map_or(0, |f| f(l)) }
}

/// Does not come back when the time is up.
unsafe fn look_at_the_clock(l: *mut lua_State) {
    unsafe {
        if let Some(f) = (*ffi::lua_callbacks(l)).interrupt {
            f(l, -1);
        }
    }
}

/// Counts work, and looks at the clock every now and then.
struct Work {
    l: *mut lua_State,
    done: usize,
}

impl Work {
    unsafe fn did(&mut self, n: usize) {
        self.done += n;
        if self.done > STEP {
            self.done = 0;
            unsafe { look_at_the_clock(self.l) };
        }
    }
}

/// A text or a number, which Luau takes for a text as well.
unsafe fn text<'a>(l: *mut lua_State, at: c_int) -> Option<&'a [u8]> {
    unsafe {
        let mut n = 0;
        let s = ffi::lua_tolstring(l, at, &mut n);
        (!s.is_null()).then(|| std::slice::from_raw_parts(s.cast(), n))
    }
}

unsafe fn whole(l: *mut lua_State, at: c_int) -> Option<c_int> {
    unsafe {
        let mut is = 0;
        let n = ffi::lua_tointegerx_(l, at, &mut is);
        (is != 0).then_some(n)
    }
}

unsafe fn is_left_out(l: *mut lua_State, at: c_int) -> bool {
    unsafe { ffi::lua_type(l, at) <= ffi::LUA_TNIL }
}

unsafe extern "C-unwind" fn any(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        luaus(l)
    }
}

/// Where `what` stands in `s` from `from` on. `what` is not empty.
unsafe fn seek(work: &mut Work, s: &[u8], what: &[u8], from: usize) -> Option<usize> {
    let last = what.len() - 1;
    for at in from..=s.len().checked_sub(what.len())? {
        unsafe { work.did(1) };
        if s[at] == what[0] && s[at + last] == what[last] {
            unsafe { work.did(what.len()) };
            if s[at..=at + last] == *what {
                return Some(at);
            }
        }
    }
    None
}

unsafe extern "C-unwind" fn find(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        // Luau says what is wrong with the arguments.
        let (Some(s), Some(what)) = (text(l, 1), text(l, 2)) else { return luaus(l) };
        if ffi::lua_toboolean(l, 4) == 0 && what.iter().any(|c| b"^$*+?.([%-".contains(c)) {
            refuse_a_huge_set(l, s, what);
            return luaus(l);
        }
        if s.len().saturating_mul(what.len()) <= STEP {
            return luaus(l);
        }
        let from = if is_left_out(l, 3) { Some(1) } else { whole(l, 3) };
        let Some(from) = from else { return luaus(l) };
        // Counted from 1, or from the end.
        let from = if from < 0 { (s.len() as i64 + 1 + from as i64).max(0) as usize } else { from as usize };
        let Some(at) = seek(&mut Work { l, done: 0 }, s, what, from.max(1) - 1) else {
            ffi::lua_pushnil(l);
            return 1;
        };
        ffi::lua_pushinteger_(l, at as c_int + 1);
        ffi::lua_pushinteger_(l, (at + what.len()) as c_int);
        2
    }
}

unsafe extern "C-unwind" fn split(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        let (Some(s), false) = (text(l, 1), is_left_out(l, 2)) else { return luaus(l) };
        let Some(by) = text(l, 2) else { return luaus(l) };
        // For a single letter Luau goes through the text once.
        if by.len() < 2 || s.len().saturating_mul(by.len()) <= STEP {
            return luaus(l);
        }
        let mut work = Work { l, done: 0 };
        let (mut from, mut n) = (0, 0);
        ffi::lua_createtable(l, 0, 0);
        loop {
            let at = seek(&mut work, s, by, from);
            let piece = &s[from..at.unwrap_or(s.len())];
            ffi::lua_pushlstring_(l, piece.as_ptr().cast::<c_char>(), piece.len());
            n += 1;
            ffi::lua_rawseti_(l, -2, n);
            let Some(at) = at else { return 1 };
            // Making a piece takes longer than looking at a letter.
            work.did(64);
            from = at + by.len();
        }
    }
}

unsafe extern "C-unwind" fn pattern(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        if let (Some(s), Some(what)) = (text(l, 1), text(l, 2)) {
            refuse_a_huge_set(l, s, what);
        }
        luaus(l)
    }
}

/// Luau looks at the clock for every step in a pattern, but `[abc]*` is one step, however long the text and the set.
unsafe fn refuse_a_huge_set(l: *mut lua_State, s: &[u8], pattern: &[u8]) {
    if s.len().saturating_mul(longest_set(pattern)) > MOST_SET {
        unsafe {
            ffi::luaL_error(l, c"The text is too long for a pattern with so much between [ and ]".as_ptr())
        };
    }
}

/// How long the longest `[ ]` can be. Rather too long than too short: every `[` counts, also one that means itself.
fn longest_set(p: &[u8]) -> usize {
    let (mut end, mut most) = (p.len(), 0);
    for at in (0..p.len()).rev() {
        // The first letter after `[` or `[^` never ends a set, and neither does one after a `%`.
        if p.get(at + 3) == Some(&b']') && p[at + 2] != b'%' {
            end = at + 3;
        }
        if p[at] == b'[' {
            most = most.max(end - at);
        }
    }
    most
}

unsafe extern "C-unwind" fn sort(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        if ffi::lua_type(l, 1) == ffi::LUA_TTABLE && is_left_out(l, 2) && has_long_texts(l) {
            ffi::lua_settop(l, 1);
            ffi::lua_pushcclosurek(l, less, c"less".as_ptr(), 0, None);
        }
        luaus(l)
    }
}

/// What `table.sort` does without a function, with a look at the clock.
unsafe extern "C-unwind" fn less(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        ffi::lua_pushboolean(l, ffi::lua_lessthan(l, 1, 2));
        1
    }
}

/// Whether comparing the texts of a list takes long because they are long. Two that begin alike are compared up to
/// the end of the shorter one, so the second longest counts.
unsafe fn has_long_texts(l: *mut lua_State) -> bool {
    unsafe {
        let n = ffi::lua_objlen_(l, 1);
        let (mut first, mut second) = (0, 0);
        for i in 1..=n {
            ffi::lua_rawgeti_(l, 1, i);
            let is_text = ffi::lua_type(l, -1) == ffi::LUA_TSTRING;
            let long = if is_text { ffi::lua_objlen_(l, -1) as usize } else { 0 };
            ffi::lua_settop(l, -2);
            if i == 1 && !is_text {
                // Then nothing but the same kind can be sorted with it.
                return false;
            }
            (first, second) = (first.max(long), second.max(long.min(first)));
        }
        let times = n as usize * (usize::BITS - (n as usize).leading_zeros()) as usize;
        times.saturating_mul(second) > 16 * STEP
    }
}

/// `table.move`. Luau writes every gap as well, and in a table without a free place each one makes it sort the whole
/// table again. Here a gap is only written over something.
unsafe extern "C-unwind" fn shift(l: *mut lua_State) -> c_int {
    unsafe {
        look_at_the_clock(l);
        let to = if is_left_out(l, 5) { 1 } else { 5 };
        let table = |at| ffi::lua_type(l, at) == ffi::LUA_TTABLE;
        let (Some(f), Some(e), Some(t)) = (whole(l, 2), whole(l, 3), whole(l, 4)) else { return luaus(l) };
        let n = e as i64 - f as i64 + 1;
        let fits = t as i64 + n - 1 <= c_int::MAX as i64;
        if !table(1) || !table(to) || !fits || !(FEW as i64..LONG_RANGE).contains(&n) {
            return luaus(l);
        }
        if ffi::lua_getreadonly(l, to) != 0 || !has_many_gaps(l, f, e) {
            return luaus(l);
        }
        let mut work = Work { l, done: 0 };
        let n = n as c_int;
        // From the end when the entries would run over themselves.
        let forward = t > e || t <= f || ffi::lua_rawequal(l, 1, to) == 0;
        for i in 0..n {
            let i = if forward { i } else { n - 1 - i };
            work.did(64);
            if ffi::lua_rawgeti_(l, 1, f + i) == ffi::LUA_TNIL {
                let over = ffi::lua_rawgeti_(l, to, t + i) != ffi::LUA_TNIL;
                ffi::lua_settop(l, -2);
                if !over {
                    ffi::lua_settop(l, -2);
                    continue;
                }
            }
            ffi::lua_rawseti_(l, to, t + i);
        }
        ffi::lua_pushvalue(l, to);
        1
    }
}

/// Goes no further than it has to, so never over many more places than there are entries.
unsafe fn has_many_gaps(l: *mut lua_State, from: c_int, to: c_int) -> bool {
    let mut gaps = 0;
    for i in from..=to {
        unsafe {
            gaps += (ffi::lua_rawgeti_(l, 1, i) == ffi::LUA_TNIL) as c_int;
            ffi::lua_settop(l, -2);
        }
        if gaps > FEW {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests;
