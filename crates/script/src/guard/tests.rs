//! Every line here is run with and without the guard. What comes out has to be the same, messages included.
use super::*;

/// The results of one chunk as text, or its message.
fn told(source: &str, guarded: bool) -> String {
    let lua = Lua::new();
    if guarded {
        prepare(&lua).unwrap();
    }
    let show = "local function show(v) if type(v) ~= 'table' then return type(v) .. ' ' .. tostring(v) end\n\
        local keys = {} for k in v do table.insert(keys, k) end\n\
        table.sort(keys, function(a, b) return tostring(a) < tostring(b) end)\n\
        local out = {} for _, k in keys do table.insert(out, tostring(k) .. '=' .. show(v[k])) end\n\
        return '#' .. #v .. ' {' .. table.concat(out, ',') .. '}' end\n\
        return function(f) local out = table.pack(pcall(f)) return show(out) end";
    let show: Function = lua.load(show).eval().unwrap();
    let f = lua.load(source).set_name("=a.luau").into_function().unwrap();
    show.call::<mlua::LuaString>(f).unwrap().to_string_lossy()
}

fn same(sources: &[&str]) {
    for source in sources {
        assert_eq!(told(source, true), told(source, false), "{source}");
    }
}

#[test]
fn small_texts_give_the_same() {
    same(&[
        "return string.find('hello', 'l')",
        "return ('hello'):find('l', 4)",
        "return ('hello'):find('l', -1), ('hello'):find('l', -2), ('hello'):find('h', -99)",
        "return string.find('hello', '', 3), string.find('', ''), string.find('abc', '', 4)",
        "return string.find('abc', '', 5), string.find('abc', '', 99, true)",
        "return string.find('a.b', '.', 1, true), string.find('a.b', '.', 2)",
        "return string.find('key = value', '(%w+)%s*=%s*(%w+)')",
        "return string.find('key', '()e()'), ('x'):find('(y)')",
        "return string.find('a\\0b\\0c', '\\0', 3, true), string.find('a\\0b', 'b')",
        "return string.find(12345, 34), string.find('a', 'a', '1')",
        "return string.split('a,b,,c'), ('a b'):split(' '), string.split('')",
        "return string.split('abc', ''), string.split('a--b--', '--'), string.split('aaa', 'aa')",
        "return string.split('a\\0\\0b', '\\0\\0'), string.split(1213, 1), string.split('ab', nil)",
        "return string.match('2026-12-30', '(%d+)-(%d+)'), string.gsub('hello', 'l', { l = 'L' })",
        "local t = {} for k, v in string.gmatch('a=1, b=2', '(%w)=(%w)') do t[k] = v end return t",
        "return string.gsub('abc', '%w', '%0%0', 2), string.gsub('abc', '[%]a-b]', '')",
        "return ('x'):rep(3), ('abc'):upper(), string.format('%5.1f|%s|%q', 1.25, 'a', 'b\"')",
        "return utf8.len('é×'), utf8.char(233), unpack({ 1, 2 }), table.unpack({ 3, 4 })",
        "local t = {} for at, c in utf8.codes('é×') do t[at] = c end return t, utf8.charpattern",
    ]);
}

#[test]
fn tables_give_the_same() {
    same(&[
        "local t = { 3, 1, 2 } table.sort(t) return t",
        "local t = { 'b', 'a', 'B', '' } table.sort(t) return t",
        "local t = { 3, 1, 2 } table.sort(t, function(a, b) return a > b end) return t",
        "local t = {} for i = 1, 200 do t[i] = string.rep('x', 9000) .. i * 7 % 200 end table.sort(t) return t",
        "return table.move({ 1, 2, 3 }, 2, 3, 1), table.move({ 1, 2, 3 }, 1, 3, 3), table.move({ 1 }, 1, 1, 5, {})",
        "return table.move({ 1 }, 1, 2e9, 2, {}), table.move({ 1, 2 }, 2, 1, 1)",
        "local t = { 1, 2, 3, [50] = 4, [90] = 5 } return table.move(t, 1, 100, 21)",
        "local t = { 1, 2, 3, [50] = 4, [90] = 5 } return table.move(t, 11, 100, 1)",
        "local t = { [60] = 4, [90] = 5 } return table.move(t, 1, 100, 1, table.create(120, 'old'))",
        "local t = { [60] = 4, [90] = 5 } return table.move(t, 1, 100, -20, { 1, 2, 3 })",
        "return table.concat({ 1, 2, 'x' }, '-'), table.find({ 'a', 'b' }, 'b'), table.pack(1, nil, 3)",
        "local t = { 1, 2, 3 } table.insert(t, 1, 0) return t, table.remove(t), #t, table.clone(t)",
    ]);
}

#[test]
fn messages_are_the_same() {
    let wrong = [
        "string.find()",
        "string.find('a')",
        "string.find({}, 'a')",
        "string.find('a', nil)",
        "string.find('a', 'b', {})",
        "string.find(string.rep('a', 2e6), 'bc', {}, true)",
        "string.find('a', '[a')",
        "string.find('a', '%')",
        "string.find('a', '(a')",
        "('a'):find()",
        "('a'):find('[')",
        "string.split()",
        "string.split('a', {})",
        "('a'):split(true)",
        "string.match('a')",
        "string.gsub('a', 'a')",
        "string.gsub('a', 'a', '%2')",
        "string.rep('a')",
        "string.rep('ab', 2e9)",
        "table.sort()",
        "table.sort({ 1 }, 2)",
        "table.sort({ 'a', 1 })",
        "table.sort({ 1, 'a' })",
        "table.sort({ {}, {} })",
        "table.sort(table.freeze({ 1, 2 }))",
        "table.move()",
        "table.move({}, 1, 2)",
        "table.move({}, 1, 2, 3, 4)",
        "table.move({}, 1, 100, 2147483600)",
        "table.move({}, 1, 100, 1, table.freeze({}))",
        "table.concat({ {} })",
        "table.unpack()",
        "unpack()",
        "utf8.char(-1)",
    ];
    for source in wrong {
        let source = format!("\n{source}");
        same(&[&source]);
        assert!(told(&source, true).contains("1=boolean false"), "{source} is no mistake");
    }
}

/// Texts that are searched here instead of by Luau.
#[test]
fn big_texts_give_the_same() {
    let s = "local s = string.rep('one two  three\\0', 9000) local w = string.rep('one two  three\\0', 20)\n";
    for rest in [
        "return s:find(w), s:find(w, 2, true), s:find(w, 100000), s:find(w, -300), s:find(w, -200)",
        "return s:find(w, -1e6), s:find(w, 0), s:find(w, 1e6), s:find(w, '5'), s:find(w .. 'x')",
        "return (s .. 'end'):find('three\\0end', 1, true), s:find(string.rep('e', 200), 1, true)",
        "return s:split(w), s:split(w .. 'x')[1] == s, (s .. 'end'):split(w), ('x' .. s):split(w)",
        "return #s:split('  three\\0one two'), s:split('  three\\0one two')[2]",
        "return s:find(s), s:split(s), ('x' .. s):find(s, 2, true), s:find('x' .. s)",
    ] {
        same(&[&format!("{s}{rest}")]);
    }
}

#[test]
fn a_set_is_never_taken_for_shorter_than_it_is() {
    for (p, n) in [
        ("abc", 0),
        ("[abc]", 4),
        ("x[abc]*y[de]", 4),
        ("[]a]", 3),
        ("[^]a]", 4),
        ("[a%]bc]", 6),
        ("[ab%%]", 6),
        ("[", 1),
        ("[abc", 4),
    ] {
        assert!(longest_set(p.as_bytes()) >= n, "{p}: {}", longest_set(p.as_bytes()));
    }
    // Short ones one after the other stay short.
    assert!(longest_set("[%w_]+".repeat(100).as_bytes()) < 12);
}
