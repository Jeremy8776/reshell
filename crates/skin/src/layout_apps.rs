//! How many app buttons fit, and with how much of their titles.

/// Titles narrower than this say nothing, so they are dropped.
const LEAST_LABEL: f32 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Buttons shown.
    pub shown: usize,
    /// Room for each title, if titles are shown.
    pub label: Option<f32>,
    /// Windows without a button. When there are any, one more place shows their number.
    pub more: usize,
    /// Length of everything together.
    pub len: f32,
}

/// `button` is the length of a button without a title; `label` the wanted room for a title and
/// `label_gap` the space before it.
pub fn fit(n: usize, room: f32, button: f32, gap: f32, label: Option<f32>, label_gap: f32) -> Fit {
    let len = |n: usize, each: f32| if n == 0 { 0.0 } else { n as f32 * (each + gap) - gap };
    if n == 0 {
        return Fit { shown: 0, label: None, more: 0, len: 0.0 };
    }
    if let Some(want) = label {
        let each = (room + gap) / n as f32 - gap;
        let l = want.min((each - button - label_gap).floor());
        if l >= LEAST_LABEL.min(want) {
            return Fit { shown: n, label: Some(l), more: 0, len: len(n, button + label_gap + l) };
        }
    }
    if len(n, button) <= room {
        return Fit { shown: n, label: None, more: 0, len: len(n, button) };
    }
    let places = (((room + gap) / (button + gap)).floor().max(1.0) as usize).min(n);
    let shown = places - 1;
    Fit { shown, label: None, more: n - shown, len: len(places, button) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_shrink_then_go_then_buttons_go() {
        let f = |room| fit(4, room, 30.0, 2.0, Some(100.0), 6.0);
        assert_eq!(f(1000.0), Fit { shown: 4, label: Some(100.0), more: 0, len: 550.0 });
        let tight = f(400.0);
        assert!(tight.label.unwrap() < 100.0 && tight.shown == 4 && tight.len <= 400.0);
        assert_eq!(f(130.0), Fit { shown: 4, label: None, more: 0, len: 126.0 });
        // Three places: two buttons and "+2".
        assert_eq!(f(100.0), Fit { shown: 2, label: None, more: 2, len: 94.0 });
        assert_eq!(f(1.0), Fit { shown: 0, label: None, more: 4, len: 30.0 });
    }

    #[test]
    fn never_longer_than_the_room() {
        for n in 1..60 {
            for room in (30..900).step_by(7) {
                let f = fit(n, room as f32, 30.0, 3.0, Some(80.0), 6.0);
                assert!(f.len <= room as f32 + 0.01, "{n} windows in {room}: {f:?}");
                assert_eq!(f.shown + f.more, n);
            }
        }
    }

    #[test]
    fn no_windows_no_room() {
        assert_eq!(fit(0, 100.0, 30.0, 2.0, None, 6.0).len, 0.0);
    }
}
