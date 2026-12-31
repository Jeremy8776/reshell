//! Three versions of a text become one: what each side has changed counts, and nothing that somebody has written is lost.
use reshell_skin::merge::{Merged, Spot, Text, merge};

fn plain(old: &str, new: &str, mine: &str) -> Merged {
    merge(old, new, mine, Text::Plain)
}
fn settings(old: &str, new: &str, mine: &str) -> Merged {
    merge(old, new, mine, Text::Settings)
}
/// Every letter a line of its own.
fn lines(s: &str) -> String {
    s.chars().map(|c| format!("{c}\n")).collect()
}
/// Letters in, letters out. Also how many places collide.
fn letters(old: &str, new: &str, mine: &str) -> (String, usize) {
    let m = plain(&lines(old), &lines(new), &lines(mine));
    (m.text.replace('\n', ""), m.collisions.len())
}
fn at(line: usize, under: &str, had: &[&str], has: &[&str], mine: &[&str]) -> Spot {
    let all = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    Spot { line, under: under.into(), had: all(had), has: all(has), mine: all(mine) }
}

#[test]
fn changes_on_different_lines_both_count() {
    assert_eq!(letters("abcdef", "aBcdef", "abcdeF"), ("aBcdeF".into(), 0));
    // Also on lines next to each other.
    assert_eq!(letters("abcd", "aBcd", "abCd"), ("aBCd".into(), 0));
    assert_eq!(letters("abcd", "abCd", "aBcd"), ("aBCd".into(), 0));
    // Something new before, after and between.
    assert_eq!(letters("abcd", "abcdx", "yabcd"), ("yabcdx".into(), 0));
    assert_eq!(letters("abcd", "acd", "abcxd"), ("acxd".into(), 0));
}

#[test]
fn the_same_change_on_both_sides_is_one_change() {
    assert_eq!(letters("abcd", "aXcd", "aXcd"), ("aXcd".into(), 0));
    assert_eq!(letters("abcd", "acd", "acd"), ("acd".into(), 0));
    assert_eq!(letters("abcd", "abxcd", "abxcD"), ("abxcD".into(), 0));
}

#[test]
fn where_both_have_changed_the_same_mine_stays_and_it_is_told() {
    let m = plain("a\nb\nc\n", "a\nB1\nB2\nc\n", "a\nmine\nc\n");
    assert_eq!(m.text, "a\nmine\nc\n");
    assert_eq!(m.collisions, [at(2, "", &["b"], &["B1", "B2"], &["mine"])]);
    assert!(m.taken.is_empty());
}

#[test]
fn what_one_deletes_and_the_other_changes_collides() {
    let gone = plain("a\nb\nc\n", "a\nc\n", "a\nmine\nc\n");
    assert_eq!(
        (&gone.text[..], &gone.collisions[..]),
        ("a\nmine\nc\n", &[at(2, "", &["b"], &[], &["mine"])][..])
    );
    let mine_gone = plain("a\nb\nc\n", "a\nnew\nc\n", "a\nc\n");
    let expected = at(2, "", &["b"], &["new"], &[]);
    assert_eq!((&mine_gone.text[..], &mine_gone.collisions[..]), ("a\nc\n", &[expected][..]));
    // A long piece that one side takes out, with a small change of the other in the middle.
    assert_eq!(letters("abcdefgh", "ah", "abcdXfgh"), ("abcdXfgh".into(), 1));
    // Around it everything goes its way.
    assert_eq!(letters("abcdefgh", "AbceFgh", "abcXefgH"), ("AbcXeFgH".into(), 1));
}

#[test]
fn additions_in_the_same_place_collide() {
    assert_eq!(letters("ab", "axb", "ayb"), ("ayb".into(), 1));
    assert_eq!(letters("", "xy", "z"), ("z".into(), 1));
}

/// What was added below a section would go to the one above it.
#[test]
fn an_addition_below_something_deleted_collides_unless_it_begins_a_section() {
    let old = "[part.a]\nx = 1\n\n[part.b]\ny = 1\n";
    let mine = "[part.a]\nx = 1\n\n[part.b]\ny = 1\nz = 2\n";
    let m = settings(old, "[part.a]\nx = 1\n\n", mine);
    assert_eq!((&m.text[..], m.collisions.len()), (mine, 1));
    let own = "[part.a]\nx = 1\n\n[part.b]\ny = 1\n\n# Mine\n[part.c]\nz = 2\n";
    let m = settings(old, "[part.a]\nx = 1\n\n", own);
    assert_eq!((&m.text[..], m.collisions.len()), ("[part.a]\nx = 1\n\n\n# Mine\n[part.c]\nz = 2\n", 0));
}

#[test]
fn a_place_says_its_line_and_its_section() {
    let old = "[panel.bar]\nsize = 40\n\n[part.clock]\ncolor = \"red\"\nfont = 12\n";
    let new = "[panel.bar]\nsize = 40\nblur = true\n\n[part.clock]\ncolor = \"blue\"\nfont = 13\n";
    let mine = "[panel.bar]\nsize = 50\n\n[part.clock]\ncolor = \"green\"\nfont = 12\n";
    let m = settings(old, new, mine);
    assert_eq!(m.text, "[panel.bar]\nsize = 50\nblur = true\n\n[part.clock]\ncolor = \"green\"\nfont = 12\n");
    assert_eq!(m.taken, [at(3, "[panel.bar]", &[], &["blur = true"], &[])]);
    let two = |c, f| [format!("color = \"{c}\""), format!("font = {f}")];
    let spot = &m.collisions[0];
    assert_eq!((spot.line, &spot.under[..]), (6, "[part.clock]"));
    assert_eq!((&spot.had[..], &spot.has[..]), (&two("red", 12)[..], &two("blue", 13)[..]));
}

/// A name that is in a file twice would make the whole file wrong.
#[test]
fn a_setting_that_both_have_added_in_different_places_collides() {
    let old = "[part.a]\none = 1\ntwo = 2\nthree = 3\n";
    let new = "[part.a]\ncolor = \"red\"\none = 1\ntwo = 2\nthree = 3\n";
    let mine = "[part.a]\none = 1\ntwo = 2\nthree = 3\ncolor = \"blue\"\n";
    let m = settings(old, new, mine);
    assert_eq!(m.text, mine);
    assert_eq!(m.collisions, [at(2, "[part.a]", &[], &["color = \"red\""], &[])]);
    // A whole section, with everything in it.
    let new = format!("[part.b]\nsize = 1\n\n{old}");
    let mine = format!("{old}\n[part.b]\nsize = 2\n");
    let m = settings(old, &new, &mine);
    assert_eq!((&m.text, m.collisions.len()), (&mine, 1));
    // The same name in another section is another setting.
    let new = format!("{old}\n[part.b]\nsize = 1\n");
    let mine = "[part.a]\nsize = 5\none = 1\ntwo = 2\nthree = 3\n";
    assert!(settings(old, &new, mine).collisions.is_empty());
    // In a script a line may be there twice.
    assert!(plain("a = 1\nb\nc\n", "x = 2\na = 1\nb\nc\n", "a = 1\nb\nc\nx = 2\n").collisions.is_empty());
}

#[test]
fn endings_stay_as_mine_has_them() {
    let m = plain("a\nb\nc\n", "a\nb\nc\nd\n", "a\r\nB\r\nc\r\n");
    assert_eq!((&m.text[..], m.collisions.len()), ("a\r\nB\r\nc\r\nd\r\n", 0));
    let m = plain("a\r\nb\r\nc\r\n", "a\r\nX\r\nc\r\n", "a\nb\nC\n");
    assert_eq!((&m.text[..], m.collisions.len()), ("a\nX\nC\n", 0));
    // Only the endings are different: nobody has changed anything.
    let m = plain("a\nb\n", "a\r\nb\r\n", "a\nb\nc\n");
    assert_eq!((&m.text[..], m.taken.len()), ("a\nb\nc\n", 0));
}

#[test]
fn the_end_of_the_file_is_as_who_changed_it_wants() {
    assert_eq!(plain("a\nb\nc\n", "a\nb\nc", "A\nb\nc\n").text, "A\nb\nc");
    assert_eq!(plain("a\nb\nc\n", "X\nb\nc\n", "a\nb\nc").text, "X\nb\nc");
    // Something comes after a line that had no ending.
    assert_eq!(plain("a\nb\nc", "a\nb\nc\nd\n", "A\nb\nc").text, "A\nb\nc\nd\n");
}

#[test]
fn a_mark_before_the_first_line_is_no_change_to_it() {
    let m = plain("a\nb\nc\n", "X\nb\nc\n", "\u{feff}a\nb\nC\n");
    assert_eq!((&m.text[..], m.collisions.len()), ("\u{feff}X\nb\nC\n", 0));
}

/// Always the same numbers, so a mistake can be found again.
struct Dice(u64);
impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
    fn text(&mut self, most: usize, kinds: usize) -> Vec<String> {
        let n = self.below(most + 1);
        (0..n).map(|_| format!("line {}", self.below(kinds))).collect()
    }
    /// The same with some lines changed, put in and taken out.
    fn edited(&mut self, from: &[String], who: &str) -> Vec<String> {
        let mut out = from.to_vec();
        for i in 0..self.below(5) {
            let at = self.below(out.len() + 1);
            match self.below(3) {
                0 => out.insert(at, format!("{who} {i}")),
                1 if at < out.len() => out[at] = format!("{who} {i}"),
                _ if at < out.len() => {
                    let to = (at + self.below(3)).min(out.len());
                    out.drain(at..to);
                }
                _ => {}
            }
        }
        out
    }
}
fn whole(lines: &[String]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

#[test]
fn who_alone_has_changed_something_gets_exactly_that() {
    let mut d = Dice(1);
    for _ in 0..3000 {
        let old = d.text(30, 12);
        let (a, b) = (whole(&old), whole(&d.edited(&old, "new")));
        for what in [Text::Plain, Text::Settings] {
            let theirs = merge(&a, &b, &a, what);
            assert_eq!((&theirs.text, theirs.collisions.len()), (&b, 0));
            let mine = merge(&a, &a, &b, what);
            assert_eq!((&mine.text, mine.collisions.len(), mine.taken.len()), (&b, 0, 0));
            let both = merge(&a, &b, &b, what);
            assert_eq!((&both.text, both.collisions.len(), both.taken.len()), (&b, 0, 0));
        }
    }
}

/// With marks of their own on all lines that are new, every one of them can be followed.
#[test]
fn nothing_is_lost_and_nothing_is_made_up() {
    let mut d = Dice(2);
    let mut told = 0;
    for _ in 0..5000 {
        let old: Vec<String> = (0..d.below(25)).map(|i| format!("old {i}")).collect();
        let (new, mine) = (d.edited(&old, "new"), d.edited(&old, "mine"));
        let m = plain(&whole(&old), &whole(&new), &whole(&mine));
        let got: Vec<&str> = m.text.lines().collect();
        let has = |l: &String| got.contains(&&l[..]);
        // Everything that I wrote is there, in my order.
        let mut rest = got.iter();
        assert!(
            mine.iter().filter(|l| l.starts_with("mine")).all(|l| rest.any(|g| g == l)),
            "{old:?} {new:?} {mine:?}"
        );
        let collided = |l: &String| m.collisions.iter().any(|c| c.has.contains(l));
        let shown = |l: &String| m.collisions.iter().any(|c| c.had.contains(l));
        // What is new there is there too, or is told.
        assert!(new.iter().filter(|l| l.starts_with("new")).all(|l| has(l) || collided(l)));
        for l in &old {
            // Who has taken a line out has done so, unless it is told.
            match (new.contains(l), mine.contains(l)) {
                (true, true) => assert!(has(l)),
                (false, true) => assert!(!has(l) || shown(l)),
                (_, false) => assert!(!has(l), "{old:?} {new:?} {mine:?}"),
            }
        }
        // Each place says what is really there.
        for s in m.taken.iter() {
            assert!(got[s.line - 1..].iter().zip(&s.has).all(|(a, b)| a == b));
        }
        for s in m.collisions.iter() {
            assert!(got[s.line - 1..].iter().zip(&s.mine).all(|(a, b)| a == b));
        }
        told += m.collisions.len();
    }
    assert!(told > 500);
}

/// The longest list of lines that two texts share, worked out in the slow way that cannot go wrong.
fn shared(a: &[String], b: &[String]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for x in a {
        let mut before = 0;
        for (i, y) in b.iter().enumerate() {
            let up = row[i + 1];
            row[i + 1] = if x == y { before + 1 } else { up.max(row[i]) };
            before = up;
        }
    }
    row[b.len()]
}

#[test]
fn as_little_as_possible_counts_as_changed() {
    let mut d = Dice(3);
    for _ in 0..5000 {
        let (old, new) = (d.text(14, 4), d.text(14, 4));
        // Something of mine that is nowhere else makes it take the long way. It stands after everything.
        let mine: Vec<String> = old.iter().cloned().chain(["mine".to_string()]).collect();
        let m = plain(&whole(&old), &whole(&new), &whole(&mine));
        let spots = m.taken.iter().chain(&m.collisions);
        let changed: usize = spots.map(|s| s.has.iter().filter(|l| *l != "mine").count()).sum();
        // A collision at the end can have lines in it that are the same.
        if m.collisions.is_empty() {
            assert_eq!(new.len() - changed, shared(&old, &new), "{old:?} {new:?}");
        }
    }
}

#[test]
fn large_files_with_nothing_in_common_end_in_good_time() {
    let some = |who: &str| (0..20000).map(|i| format!("{who}{i}\n")).collect::<String>();
    let (old, new, mine) = (some("a"), some("b"), some("c"));
    let begins = std::time::Instant::now();
    let m = plain(&old, &new, &mine);
    assert!(begins.elapsed().as_secs() < 30, "{:?}", begins.elapsed());
    assert_eq!((m.text, m.collisions.len()), (mine, 1));
    // Mostly the same is quick, and nothing is given up.
    let new = old.replace("a777\n", "x\n");
    let mine = old.replace("a19000\n", "y\ny\n");
    let m = plain(&old, &new, &mine);
    assert_eq!((m.text, m.collisions.len()), (new.replace("a19000\n", "y\ny\n"), 0));
    // As many lines as a file can have.
    let empty = "\n".repeat(256 * 1024);
    assert_eq!(plain(&empty, &format!("x\n{empty}"), &format!("{empty}y\n")).text, format!("x\n{empty}y\n"));
}
