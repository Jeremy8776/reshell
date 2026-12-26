//! Which part of the screen the windows of a panel cover. A panel at an edge gets a strip along that edge,
//! so it stays out of the way of games and videos. Every other panel can go anywhere and gets all of it.
use reshell_skin::{Edge, Num, Panel, Rect, Scene, Size};
use windows::Win32::Foundation::RECT;

/// Room for the shadow and for springs that go too far.
const SPILL: f32 = 56.0;

/// How far the panel can reach into the screen, from its edge, in all of its states as far as they are
/// written down. What only shows later makes the strip grow then.
pub fn depth(edge: Edge, panel: &Panel, s: &Scene, area: (f32, f32)) -> f32 {
    // It may stand in a second line, further in.
    let inward = if edge.vertical() { s.by.0 } else { s.by.1 }.abs();
    let reach = |r: Rect| match edge {
        Edge::Top => r.bottom(),
        Edge::Left => r.right(),
        Edge::Bottom => area.1 - r.y,
        Edge::Right => area.0 - r.x,
    };
    let body = &s.body;
    let now = reach(body.rect.offset(s.by.0, s.by.1)).max(reach(body.rect.offset(body.look.x, body.look.y)));
    let across = |p: &reshell_skin::Props| {
        let (size, away) = if edge.vertical() { (&p.width, &p.x) } else { (&p.height, &p.y) };
        let is = |n: &Num| if let Num::Is(n) = n { *n } else { 0.0 };
        let thick = if let Some(Size::Is(n)) = size { is(n) } else { 0.0 };
        thick + p.margin.or(panel.base.margin).unwrap_or(8.0) + away.as_ref().map_or(0.0, is).abs()
    };
    let states = panel.when.iter().map(|w| inward + across(&w.1)).fold(0.0, f32::max);
    let mut parts = 0f32;
    body.walk(&mut |n| {
        if n.part.is_some() && (n.sharp > 1.0 || !s.clip) {
            let more = n.sharp - 1.0;
            parts = parts.max(reach(
                n.touch.inset(-more * n.rect.w / 2.0, -more * n.rect.h / 2.0).offset(s.by.0, s.by.1),
            ));
        }
    });
    now.max(states).max(parts) + SPILL
}

/// The strip in physical pixels, never larger than the usable part of the screen.
pub fn strip(work: RECT, edge: Option<Edge>, depth: f32, scale: f32) -> RECT {
    let deep = (depth * scale).ceil() as i32;
    let mut r = work;
    match edge {
        Some(Edge::Top) => r.bottom = work.bottom.min(work.top + deep),
        Some(Edge::Left) => r.right = work.right.min(work.left + deep),
        Some(Edge::Bottom) => r.top = work.top.max(work.bottom - deep),
        Some(Edge::Right) => r.left = work.left.max(work.right - deep),
        None => {}
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::*;

    struct Tens;
    impl Measure for Tens {
        fn line(&self, text: &str, _: f32, _: u16) -> (f32, f32) {
            (text.chars().count() as f32 * 10.0, 20.0)
        }
    }

    fn deep(src: &str) -> f32 {
        deep_with(src, 0.0)
    }
    fn deep_with(src: &str, inward: f32) -> f32 {
        let skin = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let (data, mut session) = (Data::default(), Session::default());
        session.stands.insert(("a".into(), 1), Stand { shift: 90.0, inward });
        let world = World { data: &data, apps: &[], programs: &[], tray: &[], active: None };
        let area = Area { id: 1, size: (1000.0, 600.0) };
        let s = Stage { skin: &skin, session: &session, world: &world, m: &Tens }.build(0, area, &[]);
        depth(skin.edge(0).unwrap(), &skin.panels[0], &s, area.size)
    }

    #[test]
    fn it_holds_every_state_and_grown_parts() {
        let bar = "[panel.a]\nplace='bottom'\nheight=40\nmargin=10\ncontent=['b']\n\
                   [part.b]\ntype='shape'\nwidth=20\nheight=20\n";
        assert_eq!(deep(bar), 50.0 + SPILL);
        let grows = format!("{bar}[panel.a.when.hover]\nheight=100\ny=-5\n");
        assert_eq!(deep(&grows), 115.0 + SPILL);
        // In the second line it starts further in, in every state.
        assert_eq!((deep_with(bar, 52.0), deep_with(&grows, 52.0)), (102.0 + SPILL, 167.0 + SPILL));
        // The middle of the bar is 30 from the edge, and twice 60 reaches 60 further.
        let near = bar.replace("height=20", "height=60\nnear={reach=50,zoom=2}");
        assert_eq!(deep(&near), 90.0 + SPILL);
    }

    #[test]
    fn strips_lie_along_their_edge() {
        let work = RECT { left: -100, top: 0, right: 900, bottom: 600 };
        let of = |e| strip(work, e, 80.0, 1.5);
        assert_eq!(of(Some(Edge::Bottom)), RECT { top: 480, ..work });
        assert_eq!(of(Some(Edge::Left)), RECT { right: 20, ..work });
        assert_eq!(strip(work, Some(Edge::Top), 9000.0, 1.0), work);
        assert_eq!(of(None), work);
    }
}
