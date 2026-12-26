//! Parts that grow as the mouse comes closer. How close it is gets worked out from the places without any
//! growing, or growing parts would run after the mouse.
use crate::skin::Flow;
use crate::tree::Inst;

/// Size of a part `far` away from the mouse: `zoom` right under it, falling softly to 1 at `reach`.
fn grown(far: f32, reach: f32, zoom: f32) -> f32 {
    let t = (far / reach).clamp(0.0, 1.0);
    let soft = (std::f32::consts::FRAC_PI_2 * t).cos().powi(2);
    1.0 + (zoom - 1.0) * soft
}

/// Where a part began and ended along the flow, by its key.
pub type Before = Vec<(String, f32, f32)>;

/// Set the size of every part that feels the mouse. `mouse` is measured from the corner of the panel.
/// Gives the places from before, or nothing when no part cares.
pub fn zoom(kids: &mut [Inst], flow: Flow, mouse: (f32, f32)) -> Before {
    let mut out = vec![];
    walk(kids, flow, mouse, flow, (0.0, 0.0), &mut out);
    out
}

fn along(flow: Flow, (x, y): (f32, f32)) -> f32 {
    if flow == Flow::Column { y } else { x }
}

fn walk(kids: &mut [Inst], flow: Flow, mouse: (f32, f32), main: Flow, at: (f32, f32), out: &mut Before) {
    for k in kids.iter_mut().filter(|k| !k.absent) {
        let (x, y) = (at.0 + k.at.0, at.1 + k.at.1);
        if let Some(n) = k.props.near {
            let (dx, dy) = ((mouse.0 - x - k.size.0 / 2.0).abs(), (mouse.1 - y - k.size.1 / 2.0).abs());
            // In a row it does not matter how high the mouse is.
            let far = match flow {
                Flow::Row => dx,
                Flow::Column => dy,
                _ => dx.hypot(dy),
            };
            k.zoom = grown(far, n.reach, n.zoom);
            let start = along(main, (x, y));
            out.push((k.key.clone(), start, start + along(main, k.size)));
        }
        let flow = k.flow;
        walk(&mut k.kids, flow, mouse, main, (x, y), out);
    }
}

/// How far the panel has to move so that what was under the mouse is under it again. `now` is the mouse
/// from where the panel would start, `before` from where it started without growing.
pub fn drift(kids: &[Inst], before: &Before, main: Flow, now: f32, mouse: (f32, f32)) -> f32 {
    let mut places = vec![];
    ends(kids, main, (0.0, 0.0), &mut places);
    let m = along(main, mouse);
    // The place that the mouse was on, between the ends of the parts around it.
    let mut points: Vec<(f32, f32)> = vec![];
    for (key, a, b) in before {
        if let Some((_, c, d)) = places.iter().find(|p| p.0 == *key) {
            points.extend([(*a, *c), (*b, *d)]);
        }
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let to = match points.iter().position(|p| p.0 > m) {
        None => points.last().map(|p| p.1 + m - p.0),
        Some(0) => points.first().map(|p| p.1 + m - p.0),
        Some(i) => {
            let (a, b) = (points[i - 1], points[i]);
            Some(a.1 + (m - a.0) / (b.0 - a.0).max(0.001) * (b.1 - a.1))
        }
    };
    to.map_or(0.0, |to| now - to)
}

fn ends(kids: &[Inst], main: Flow, at: (f32, f32), out: &mut Before) {
    for k in kids.iter().filter(|k| !k.absent) {
        let (x, y) = (at.0 + k.at.0, at.1 + k.at.1);
        if k.props.near.is_some() {
            let middle = along(main, (x + k.size.0 / 2.0, y + k.size.1 / 2.0));
            let half = along(main, k.size) * k.zoom / 2.0;
            out.push((k.key.clone(), middle - half, middle + half));
        }
        ends(&k.kids, main, (x, y), out);
    }
}

#[cfg(test)]
mod tests {
    use super::grown;

    #[test]
    fn growing_is_soft_and_ends_at_the_reach() {
        assert_eq!(grown(0.0, 100.0, 1.6), 1.6);
        assert!(
            (grown(100.0, 100.0, 1.6) - 1.0).abs() < 1e-6 && (grown(900.0, 100.0, 1.6) - 1.0).abs() < 1e-6
        );
        assert!((grown(50.0, 100.0, 1.6) - 1.3).abs() < 1e-3);
        assert!(grown(1.0, 100.0, 1.6) > 1.599, "no edge right under the mouse");
        assert!(grown(20.0, 100.0, 0.5) < 1.0, "things can also shrink away");
    }
}
