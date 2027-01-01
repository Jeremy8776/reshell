//! What tests of the drawing need: a part of a skin, and all that an update has to know.
use super::{Ctx, Images};
use crate::fonts::Lettering;
use crate::screens::Effects;
use reshell_skin::*;
use std::collections::HashMap;
use std::time::Instant;

/// The text of a skin with only one, at rest or under the mouse.
pub fn text(more: &str, hover: bool) -> Node {
    scene(&format!("[panel.p]\ncontent=['t']\n[part.t]\ntext='x'\n{more}"), |s| {
        s.hover = hover.then(|| "p@1/t".into());
    })
    .body
    .find("p@1/t")
    .unwrap()
    .clone()
}

/// The first panel of this skin, after something has happened in it.
pub fn scene(skin: &str, what: impl FnOnce(&mut Session)) -> Scene {
    let skin = parse(skin).unwrap();
    let mut session = Session::default();
    session.adopt(&skin);
    what(&mut session);
    let (data, notices) = (Data::default(), Default::default());
    let world = World {
        data: &data,
        names: reshell_skin::DayNames::english(),
        apps: &[],
        programs: &[],
        tray: &[],
        active: None,
        pins: &[],
        notices: &notices,
    };
    struct Ten;
    impl Measure for Ten {
        fn line(&self, text: &str, _: f32, _: u16) -> (f32, f32) {
            (text.len() as f32 * 10.0, 20.0)
        }
    }
    let stage = Stage { skin: &skin, session: &session, world: &world, m: &Ten };
    stage.build(0, Area { id: 1, size: (800.0, 600.0) }, &[])
}

/// On a screen at 150%, while nothing else happens.
pub fn with(test: impl FnOnce(&Ctx)) {
    let _queue = crate::ready().unwrap();
    let gfx = crate::paint::painter().unwrap();
    let (images, letters) = (Images::new("".into()), Lettering::new("skin.toml".into()));
    test(&Ctx {
        gfx: &gfx,
        scale: 1.5,
        now: Instant::now(),
        effects: Effects { animation: true, transparency: true, taste: None },
        pictures: &HashMap::new(),
        images: &images,
        letters: &letters,
        wall: None,
        first: false,
        repaint: false,
        held: false,
        carried: false,
        hand: None,
        place: None,
    });
}
