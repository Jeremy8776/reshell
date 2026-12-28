//! What the main thread can ask of the one in `keeper`.
use crate::keeper::Want;

pub(crate) enum Todo {
    /// Whether the person has just decided this. Otherwise it is an earlier decision, from the settings.
    Hide {
        now: bool,
    },
    Show,
    /// Give back what an earlier run may have left.
    Repair,
    /// Something about the taskbar may have changed.
    Check,
    /// The same, some time after new rooms. Nobody waits for it, so it must not take the place of one that has a number.
    LookLater,
    Rooms(Vec<Want>),
    /// Of the guard with this number.
    GuardGone(usize),
    End,
}

/// Of what has come together while Explorer was busy, only the last look and the last list of rooms count.
pub(crate) fn without_old(mut all: Vec<(u64, Todo)>) -> Vec<(u64, Todo)> {
    let last = |all: &[(u64, Todo)], is: fn(&Todo) -> bool| all.iter().rposition(|t| is(&t.1));
    let kinds: [fn(&Todo) -> bool; 2] = [|t| matches!(t, Todo::Check), |t| matches!(t, Todo::Rooms(_))];
    for is in kinds {
        let keep = last(&all, is);
        let mut at = 0;
        all.retain(|t| {
            at += 1;
            !is(&t.1) || Some(at - 1) == keep
        });
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_look_and_the_last_rooms_count() {
        let all = vec![
            (1, Todo::Check),
            (2, Todo::Rooms(vec![])),
            (3, Todo::Hide { now: true }),
            (4, Todo::Check),
            (5, Todo::Rooms(vec![])),
            (6, Todo::Show),
        ];
        let left: Vec<u64> = without_old(all).iter().map(|t| t.0).collect();
        assert_eq!(left, [3, 4, 5, 6]);
    }
}
