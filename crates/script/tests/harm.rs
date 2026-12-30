//! Scripts that mean harm, or are made so badly that they would do harm. The cases come from the trial in
//! which Luau was chosen, see docs/DECISIONS.md.
mod common;
use common::*;
use reshell_script::MOST_TIME;
use std::time::{Duration, Instant};

/// Stopped, and soon enough that nobody would notice more than one missed frame or two.
fn stopped(source: &str) -> reshell_skin::Problem {
    let began = Instant::now();
    let p = fault(source);
    let took = began.elapsed();
    // The limit is 50 ms. The rest is for a slow build on a busy computer.
    assert!(took < Duration::from_millis(400), "{took:?} for {source}");
    p
}

#[test]
fn endless_loops_are_stopped() {
    for source in [
        "while true do end",
        "repeat until false",
        "local function f() while true do end end\npcall(f)",
        "while true do pcall(function() while true do end end) end",
        "for i = 1, math.huge do local x = i * 2 end",
        "local t = setmetatable({}, { __index = function(t, k) return t[k + 1] end })\nlocal x = t[1]",
        "local f\nf = function() return f() end\nf()",
        "xpcall(function() while true do end end, function() while true do end end)",
    ] {
        let p = stopped(source);
        let known = ["50 ms", "overflow", "memory"].iter().any(|w| p.message.contains(w));
        assert!(known, "{source}: {p}");
    }
    let p = stopped("local x = 1\n\nwhile true do\nx += 1\nend");
    assert!((3..=5).contains(&p.line) && p.message.contains("50 ms"), "{p}");
}

#[test]
fn endless_recursion_is_stopped() {
    let p = stopped("local function f(n) return 1 + f(n + 1) end\nf(1)");
    assert!(p.message.contains("overflow") || p.message.contains("50 ms"), "{p}");
    stopped("local function f() pcall(f) pcall(f) end\nf()\nwhile true do f() end");
}

#[test]
fn memory_has_an_end() {
    for source in [
        "local s = 'x'\nwhile true do s = s .. s end",
        "local s = string.rep('x', 1e9)",
        "local t = {}\nwhile true do t[#t + 1] = string.rep('x', 1e5) .. #t end",
        "local t = {}\nwhile true do t = { t, {}, {}, {} } end",
        "local t = table.create(1e8, 0)",
        "local t = {}\nfor i = 1, 1e9 do t[i] = i end",
        "local s = string.rep('ab', 1e6)\nlocal t = {}\nwhile true do t[#t + 1] = s:upper() .. #t end",
        "local keep = {}\npcall(function() while true do keep[#keep + 1] = table.create(1e5, 1) end end)\n\
         while true do keep[#keep + 1] = table.create(1e5, 1) end",
    ] {
        let p = stopped(source);
        let known =
            ["memory", "50 ms", "too large", "too long", "overflow"].iter().any(|w| p.message.contains(w));
        assert!(known, "{source}: {p}");
    }
}

#[test]
fn slow_work_inside_a_library_function_is_stopped() {
    for source in [
        "local s = string.rep('a', 1e5)\nstring.find(s, string.rep('a*', 30) .. 'b')",
        "local s = string.rep('a', 1e5)\nwhile true do string.gsub(s, 'a', 'bb') end",
        "local t = {}\nfor i = 1, 1e5 do t[i] = -i end\nwhile true do table.sort(t, function(a, b) return a < b end) end",
        "local t = table.create(1e5, 'x')\nwhile true do table.concat(t) end",
        "string.format(string.rep('%99.99f', 1e4), 1)\nwhile true do string.rep('x', 1e6) end",
    ] {
        stopped(source);
    }
}

/// Luau itself does not look at the clock in any of these. Without `guard.rs` most of them take many seconds.
#[test]
fn a_single_call_that_takes_long_is_stopped() {
    // As good as everywhere in the text, but never quite.
    let nearly =
        "local s = string.rep('a', 5e6)\nlocal p = string.rep('a', 1e6) .. 'b' .. string.rep('a', 1e6)\n";
    let set = "local s = string.rep('a', 1e6)\nlocal p = '[' .. string.rep('b', 1e5) .. 'a]*$'\n";
    let slow = "local big = table.create(3e5, 1)\nlocal mt = { __eq = table.find, __lt = table.find }\n\
        setmetatable(big, mt)\nlocal t = table.create(2e4, big)\n";
    for (start, call) in [
        (nearly, "string.find(s, p, 1, true)"),
        (nearly, "string.find(s, p)"),
        (nearly, "s:find(p, 1, true)"),
        (nearly, "s:find(p)"),
        (nearly, "string.split(s, p)"),
        (nearly, "s:split(p)"),
        (nearly, "string.gsub(s, p, '')"),
        (set, "string.find(s, p)"),
        (set, "s:match(p)"),
        (set, "s:gsub(p, '')"),
        (set, "for x in s:gmatch(p) do end"),
        (slow, "table.sort(t)"),
        (slow, "table.sort(t, table.find)"),
        (slow, "table.find(t, setmetatable(table.clone(t), mt))"),
        (
            "local a = string.rep('a', 3e6)\nlocal b = a .. 'b'\nlocal t = {}\nfor i = 1, 5e4 do t[i] = i % 2 == 0 and a or b end\n",
            "table.sort(t)",
        ),
        (
            "local a = string.rep('a', 2e6)\nlocal t = {}\nfor i = 1, 3e4 do t[i] = i < 4 and a .. i or t[i - 3] end\n",
            "table.sort(t)",
        ),
        (
            "local e = setmetatable(table.create(5e5, ''), { __tostring = table.concat })\n",
            "string.format(string.rep('%*', 5e3), table.unpack(table.create(5e3, e)))",
        ),
    ] {
        let p = stopped(&format!("{start}{call}"));
        assert!(p.message.contains("50 ms") || p.message.contains("too long"), "{call}: {p}");
        assert_eq!(p.line, start.lines().count() + 1, "{call}: {p}");
        // Catching it does not help.
        stopped(&format!("{start}while true do pcall(function() {call} end) end"));
    }
}

/// Gaps cost nothing, so this gets through instead. It is small, because a slow computer has to get through it in 50 ms
/// as well. Without `guard.rs` it takes far longer than that on any.
#[test]
fn moving_gaps_into_a_full_table_is_quick() {
    let began = Instant::now();
    let d = Desk::new(
        "local d = {}\nfor i = 1, 8190 do d['k' .. i] = 1 end\ntable.move({ 7 }, 1, 12000, 5e6, d)\nmy.x = d[5e6]",
    );
    assert_eq!(d.num("x"), 7.0);
    assert!(began.elapsed() < Duration::from_millis(400));
}

#[test]
fn nothing_of_the_computer_is_in_reach() {
    for name in [
        "io",
        "os",
        "package",
        "debug",
        "require",
        "loadstring",
        "load",
        "loadfile",
        "dofile",
        "getfenv",
        "setfenv",
        "collectgarbage",
        "gcinfo",
        "newproxy",
        "coroutine",
        "buffer",
    ] {
        let d = Desk::new(&format!("my.there = {name} ~= nil"));
        assert_eq!(d.num("there"), 0.0, "{name}");
    }
    // Compiled code could break out of Luau, so only text is taken.
    assert!(reshell_script::check("a.luau", "\u{6}\u{3}\u{1}\u{4}print\u{0}").is_err());
}

#[test]
fn libraries_cannot_be_changed() {
    for source in [
        "string.rep = nil",
        "math.pi = 3",
        "table.insert = print",
        "getmetatable('').__index = nil",
        "getmetatable('').__add = print",
        "rawset(string, 'rep', nil)",
        "data.cpu = 1",
        "data.apps[1].title = 'x'",
        "table.insert(data.apps, {})",
        "rawset(data, 'cpu', 1)",
        "setmetatable(data, {})",
    ] {
        let p = fault(source);
        assert!(!p.message.is_empty(), "{source}");
    }
    // A name of its own only covers the one below, for this script alone.
    let d = Desk::new("math = { pi = 3 }\nmy.x = math.pi");
    assert_eq!(d.num("x"), 3.0);
    assert!(Desk::new("my.x = math.pi").num("x") > 3.1);
}

#[test]
fn what_it_wants_has_limits() {
    for (source, part) in [
        ("while true do open('today') end", "200"),
        ("for i = 1, 101 do after(1000, print) end", "100"),
        ("my.x = 0 / 0", "divided"),
        ("my.x = 1 / 0", "divided"),
        ("my.x = print", "function"),
        ("my.x = string.rep('x', 6000)", "5000"),
        ("my.x = string.rep('x', 1e6)", "5000"),
        ("my.x = {}\nfor i = 1, 501 do my.x[i] = {} end", "500"),
        ("for i = 1, 501 do my['a' .. i] = i end", "500"),
        ("my.x = { {} }\nfor i = 1, 41 do my.x[1]['a' .. i] = i end", "40"),
        ("my.x = { { a = {} } }", "table"),
        ("my.x = { a = 1 }", "local variable"),
        ("my.x = my", "local variable"),
        ("my['a b'] = 1", "letters"),
        ("my[1] = 1", "name"),
        ("my = {}", "replaced"),
        ("my = nil", "replaced"),
    ] {
        let p = stopped(source);
        assert!(p.message.contains(part), "{source}: {p}");
    }
    let mut d = Desk::new("for i = 1, 1e3 do print(string.rep('x', 1e4)) end");
    assert_eq!((d.out.said.len(), d.out.said[0].len()), (20, 500));
    // Functions that wait count together, whichever call they come from.
    d.start("function more() for i = 1, 60 do after(1000, print) end end").unwrap();
    d.call("more").unwrap();
    assert!(d.call("more").unwrap_err().message.contains("100"));
}

#[test]
fn a_call_that_never_ends_is_stopped_as_well() {
    let mut d = Desk::new("function f() while true do end end\nfunction g() my.x = 1 end");
    let p = d.call("f").unwrap_err();
    assert_eq!((p.file.as_str(), p.line), ("a.luau", 1));
    // The time is counted for each call, not together. Each one is short, because a busy computer can hold up a long one
    // until its time is over.
    let mut d = Desk::new("function g() for i = 1, 1e3 do my.x = i end end");
    let began = Instant::now();
    while began.elapsed() < MOST_TIME * 3 {
        d.call("g").unwrap();
    }
}

#[test]
fn metatables_cannot_get_code_into_the_program() {
    // Whatever `my` pretends to be, only what lies in it is read.
    let d = Desk::new(
        "setmetatable(my, { __index = function() while true do end end, __iter = error, __len = error })\n\
         my.x = 1\nprint(setmetatable({}, { __tostring = function() while true do end end }))",
    );
    assert_eq!((d.num("x"), d.out.said[0].as_str()), (1.0, "(table)"));
}
