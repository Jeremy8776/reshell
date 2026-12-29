//! The order of the entries of a folder. As in Explorer, a number in a name counts as a number: "Page 9" comes before
//! "Page 10". It is worked out here and not by Windows, because sorting needs an order that never contradicts itself.
use crate::entries::Raw;
use crate::groups::Groups;
use crate::listing::{Kind, Sort};
use std::cmp::Ordering;
use std::iter::Peekable;
use std::str::Chars;

/// Only the first `most`, in order. The others need not be sorted, which matters for 100,000 of them.
pub(crate) fn first(all: &mut Vec<Raw>, sort: (Sort, bool), groups: Option<&Groups>, most: usize) {
    first_of(all, |r| r, sort, groups, most);
}

/// The same for anything that has such an entry in it.
pub(crate) fn first_of<T>(
    all: &mut Vec<T>,
    raw: impl Fn(&T) -> &Raw,
    sort: (Sort, bool),
    groups: Option<&Groups>,
    most: usize,
) {
    let grouped = |a: &Raw, b: &Raw| groups.map_or(Ordering::Equal, |g| g.compare(a, b));
    let by = |a: &T, b: &T| grouped(raw(a), raw(b)).then_with(|| compare(raw(a), raw(b), sort));
    if all.len() > most {
        all.select_nth_unstable_by(most, by);
        all.truncate(most);
    }
    all.sort_unstable_by(by);
}

/// With `true` the other way round, but folders stay first where they are.
fn compare(a: &Raw, b: &Raw, (sort, turned): (Sort, bool)) -> Ordering {
    let turn = |o: Ordering| if turned { o.reverse() } else { o };
    let folders = || (b.kind == Kind::Folder).cmp(&(a.kind == Kind::Folder));
    let first = match sort {
        Sort::Name => folders(),
        Sort::Changed => turn(b.time.cmp(&a.time)),
        Sort::Size => turn(folders().reverse().then(b.size.cmp(&a.size))),
        Sort::Kind => folders().then_with(|| turn(a.ending.cmp(&b.ending))),
    };
    let names = natural(&a.key, &b.key);
    let names = if sort == Sort::Name { turn(names) } else { names };
    // Two names can differ in nothing but large and small letters.
    first.then(names).then_with(|| a.file.cmp(&b.file))
}

pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let digits = |c: Option<&char>| c.is_some_and(char::is_ascii_digit);
        let one = if digits(x.peek()) && digits(y.peek()) {
            let (n, m) = (number(&mut x), number(&mut y));
            n.len().cmp(&m.len()).then(n.cmp(&m))
        } else {
            match (x.next(), y.next()) {
                (None, None) => break,
                (c, d) => c.cmp(&d),
            }
        };
        if one != Ordering::Equal {
            return one;
        }
    }
    // "01" and "1" are the same number and not the same name.
    a.cmp(b)
}

/// The digits that come next, without zeros in front.
fn number(c: &mut Peekable<Chars>) -> String {
    let mut out = String::new();
    while let Some(d) = c.next_if(char::is_ascii_digit) {
        if d != '0' || !out.is_empty() {
            out.push(d);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(name: &str, kind: Kind, size: u64, time: i64) -> Raw {
        let ending = name.rsplit_once('.').map_or("", |e| e.1);
        Raw::made(name, kind, ending, size, time)
    }
    fn sorted(sort: Sort, most: usize) -> Vec<String> {
        turned((sort, false), most)
    }
    fn turned(sort: (Sort, bool), most: usize) -> Vec<String> {
        let mut all = vec![
            raw("b10.txt", Kind::File, 5, 40),
            raw("b9.txt", Kind::File, 70, 10),
            raw("Zoo", Kind::Folder, 0, 30),
            raw("a.zip", Kind::File, 9, 20),
            raw("old", Kind::Folder, 0, 1),
        ];
        first(&mut all, sort, None, most);
        all.into_iter().map(|r| r.file).collect()
    }

    #[test]
    fn each_order() {
        assert_eq!(sorted(Sort::Name, 9), ["old", "Zoo", "a.zip", "b9.txt", "b10.txt"]);
        assert_eq!(sorted(Sort::Changed, 9), ["b10.txt", "Zoo", "a.zip", "b9.txt", "old"]);
        assert_eq!(sorted(Sort::Size, 9), ["b9.txt", "a.zip", "b10.txt", "old", "Zoo"]);
        assert_eq!(sorted(Sort::Kind, 9), ["old", "Zoo", "b9.txt", "b10.txt", "a.zip"]);
        assert_eq!(sorted(Sort::Name, 3), ["old", "Zoo", "a.zip"], "the first ones, not any three");
        assert!(sorted(Sort::Name, 0).is_empty());
    }

    #[test]
    fn groups_stand_together() {
        let grouped = |by, turned, sort| {
            let mut all = vec![raw("b.txt", Kind::File, 5, 40), raw("Zoo", Kind::Folder, 0, 30)];
            all.extend([raw("a.zip", Kind::File, 9, 20), raw("a.txt", Kind::File, 1, 10)]);
            let g = Groups { by, turned, days: crate::groups::Days::now() };
            first(&mut all, sort, Some(&g), 9);
            all.into_iter().map(|r| r.file).collect::<Vec<_>>()
        };
        let name = (Sort::Name, false);
        assert_eq!(grouped(Sort::Kind, false, name), ["Zoo", "a.txt", "b.txt", "a.zip"]);
        assert_eq!(grouped(Sort::Kind, false, (Sort::Size, false)), ["Zoo", "b.txt", "a.txt", "a.zip"]);
        assert_eq!(grouped(Sort::Kind, true, name), ["a.zip", "a.txt", "b.txt", "Zoo"]);
    }

    #[test]
    fn the_other_way_round() {
        assert_eq!(turned((Sort::Name, true), 9), ["Zoo", "old", "b10.txt", "b9.txt", "a.zip"]);
        assert_eq!(turned((Sort::Changed, true), 9), ["old", "b9.txt", "a.zip", "Zoo", "b10.txt"]);
        assert_eq!(turned((Sort::Size, true), 9), ["old", "Zoo", "b10.txt", "a.zip", "b9.txt"]);
        assert_eq!(turned((Sort::Kind, true), 9), ["old", "Zoo", "a.zip", "b9.txt", "b10.txt"]);
    }

    #[test]
    fn numbers_in_names_count_as_numbers() {
        let mut all =
            ["10", "9", "a10b", "a9b", "a09b", "a", "a99999999999999999999999", "é", "a-1", "0", "00"];
        all.sort_by(|a, b| natural(a, b));
        assert_eq!(
            all,
            ["0", "00", "9", "10", "a", "a-1", "a09b", "a9b", "a10b", "a99999999999999999999999", "é"]
        );
    }

    /// Rust ends the program when an order contradicts itself.
    #[test]
    fn the_order_never_contradicts_itself() {
        let bits = ["", "0", "1", "01", "10", "a", "b", "-", " ", "é"];
        let all: Vec<String> = bits
            .iter()
            .flat_map(|a| bits.iter().flat_map(move |b| bits.map(|c| format!("{a}{b}{c}"))))
            .collect();
        for a in all.iter().step_by(7) {
            for b in &all {
                assert_eq!(natural(a, b), natural(b, a).reverse(), "{a:?} {b:?}");
                assert_eq!(natural(a, b) == Ordering::Equal, a == b);
                for c in all.iter().step_by(13) {
                    if natural(a, b).is_lt() && natural(b, c).is_lt() {
                        assert!(natural(a, c).is_lt(), "{a:?} {b:?} {c:?}");
                    }
                }
            }
        }
    }
}
