//! What the base has changed and where that collides, in words: for the terminal, for the file `conflicts.txt`, and for the control
//! panel.
//!
//! Invariant: lines of a base can be a stranger's. They are shown without anything that a terminal would obey.
use super::plan::{Change, Place, Plan};
use super::record::Record;
use reshell_skin::merge::Spot;

/// Lines of one place. The rest is in the files.
const MOST_LINES: usize = 12;
/// Letters of one line.
const LONGEST: usize = 160;
/// Places that the terminal gets.
const MOST_PLACES: usize = 200;

/// Something that somebody has written, on one line.
pub fn clean(line: &str) -> String {
    let good: String = line.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| shown(*c)).collect();
    if good.chars().count() <= LONGEST {
        return good;
    }
    good.chars().take(LONGEST).collect::<String>() + "…"
}

/// Not the signs that move the cursor, or turn the direction of writing round.
pub fn shown(c: char) -> bool {
    !c.is_control()
        && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Where it is, such as `skin.toml, line 12, in [part.clock]`.
pub fn at(p: &Place) -> String {
    match &p.what {
        Change::Whole(_) => p.file.clone(),
        Change::Lines(s) if s.under.is_empty() => format!("{}, line {}", p.file, s.line),
        Change::Lines(s) => format!("{}, line {}, in {}", p.file, s.line, clean(&s.under)),
    }
}

/// These lines, each behind a sign. Of many only the first ones.
pub fn some(sign: &str, lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> =
        lines.iter().take(MOST_LINES).map(|l| format!("{sign}{}", clean(l)).trim_end().to_string()).collect();
    if lines.len() > MOST_LINES {
        out.push(format!("{sign}… and {} more lines", lines.len() - MOST_LINES));
    }
    out
}

/// What an update brings here.
pub fn brings(p: &Place) -> Vec<String> {
    match &p.what {
        Change::Whole(says) => vec![says.to_string()],
        Change::Lines(s) => some("- ", &s.had).into_iter().chain(some("+ ", &s.has)).collect(),
    }
}

/// What stands against what. Each with its heading.
pub fn sides(s: &Spot) -> [(&'static str, Vec<String>); 3] {
    let or =
        |lines: &[String], none: &str| if lines.is_empty() { vec![none.into()] } else { some("", lines) };
    [
        ("The base had", or(&s.had, "nothing here")),
        ("The base has", or(&s.has, "nothing here any more")),
        ("Yours, which stays", or(&s.mine, "nothing here, or it is further up or down")),
    ]
}

fn collision(p: &Place) -> String {
    let mut out = format!("{}\n", at(p));
    match &p.what {
        Change::Whole(says) => out += &format!("  {says}.\n"),
        Change::Lines(s) => {
            for (title, lines) in sides(s) {
                out += &format!("  {title}:\n");
                lines.iter().for_each(|l| out += &format!("    {l}\n"));
            }
        }
    }
    out
}

/// The file that lies in the skin until the next update.
pub fn conflicts(now: &Record, all: &[Place]) -> String {
    let mut out = format!(
        "Here both you and the base, {}, had changed the same when you took over its version of Reshell {}.\n\
         Yours stayed. Look at each, take over what you like, and delete this file when you are done.\n\
         The lines are counted as they were right after that update.\n",
        clean(&now.called()),
        clean(&now.reshell)
    );
    all.iter().for_each(|p| out += &format!("\n{}", collision(p)));
    out
}

/// What an update would do, or has done, for a terminal.
pub fn told(p: &Plan) -> String {
    let mut out = String::new();
    if !p.taken.is_empty() {
        out += "\nNew in the base:\n";
        for one in p.taken.iter().take(MOST_PLACES) {
            match &one.what {
                Change::Whole(says) => out += &format!("  {} {says}\n", one.file),
                Change::Lines(_) => {
                    out += &format!("  {}\n", at(one));
                    brings(one).iter().for_each(|l| out += &format!("    {l}\n"));
                }
            }
        }
    }
    if !p.collisions.is_empty() {
        out += "\nBoth you and the base have changed these. Yours stays:\n";
        for one in p.collisions.iter().take(MOST_PLACES) {
            collision(one).lines().for_each(|l| out += &format!("  {l}\n"));
        }
    }
    let more = p.taken.len().saturating_sub(MOST_PLACES) + p.collisions.len().saturating_sub(MOST_PLACES);
    if more > 0 {
        out += &format!("\n… and {more} more places\n");
    }
    if p.taken.is_empty() && p.collisions.is_empty() {
        out += "\nNothing of that changes your skin.\n";
    }
    if !p.wants.is_empty() {
        out += "\nThe skin will ask for the first time to:\n";
        p.wants.iter().for_each(|w| out += &format!("  {w}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(all: &[&str]) -> Vec<String> {
        all.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_stranger_cannot_steer_the_terminal() {
        assert_eq!(clean("a\u{1b}[2Jb\r\u{202e}c\td"), "a[2Jbc d");
        assert_eq!(clean(&"x".repeat(500)).chars().count(), LONGEST + 1);
    }

    #[test]
    fn a_collision_shows_all_three_sides() {
        let spot = Spot {
            line: 4,
            under: "[part.clock]".into(),
            had: lines(&["font = 12"]),
            has: vec![],
            mine: lines(&["font = 14"]),
        };
        let says = collision(&Place { file: "skin.toml".into(), what: Change::Lines(spot) });
        assert!(says.starts_with("skin.toml, line 4, in [part.clock]\n"), "{says}");
        for part in ["had:\n    font = 12\n", "nothing here any more\n", "stays:\n    font = 14\n"] {
            assert!(says.contains(part), "{says}");
        }
    }

    #[test]
    fn many_lines_are_cut_short() {
        let all = some("+ ", &vec!["a".to_string(); 40]);
        assert_eq!((all.len(), &all[MOST_LINES][..]), (MOST_LINES + 1, "+ … and 28 more lines"));
    }
}
