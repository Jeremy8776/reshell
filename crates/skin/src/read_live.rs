//! Reads `[data.name]` with `from = "ping"` and `from = "sound"`, two sources that say how something is at this moment.
use crate::feed::Origin;
use crate::reader::{Reader, Section};
use crate::skin::Skin;
use reshell_address::Target;

/// More would be thinner than a line on most panels.
const MOST_BANDS: f32 = 64.0;

pub fn ping(s: &Section) -> Option<Origin> {
    let every = s.number("every", 5.0..=3600.0).unwrap_or(30.0);
    if !s.has("host") {
        s.rd.report(s.at, "a ping needs host = and what to ping, such as \"192.168.1.1\"");
    }
    let (text, at) = s.text("host")?;
    if text.contains(['{', '}']) {
        s.rd.report(at, "the host must stand here itself, because the person allows exactly that one");
        return None;
    }
    let host = Target::parse(text).map_err(|e| s.rd.report(at, e)).ok()?;
    Some(Origin::Ping { host, every })
}

pub fn sound(s: &Section) -> Origin {
    let bands = s.number("bands", 1.0..=MOST_BANDS);
    if let (Some(n), Some(v)) = (bands.filter(|n| n.fract() != 0.0), s.get("bands")) {
        s.rd.report(v.span().start, format!("bands is a whole number, not {n}"));
    }
    Origin::Sound { bands: bands.unwrap_or(16.0) as u8 }
}

pub fn check(rd: &Reader, at: usize, skin: &Skin, host: &Target) {
    let leave = host.permission();
    if !skin.asks.web.contains(&leave) {
        rd.report(at, format!("this needs permission: add web = [\"{leave}\"] under [permissions]"));
    }
}
