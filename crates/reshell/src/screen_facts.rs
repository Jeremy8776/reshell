//! What a skin can show about the screens: their names, how many pixels they have, their scale and how often they
//! draw. Read only while a skin shows them, and again when Windows says that something about them has changed.
use crate::app::App;
use crate::screens::Screen;
use reshell_skin::{Record, Val};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::POINTL;

/// One screen with an output that is in use.
struct Output {
    /// Where it begins on the desktop.
    at: (i32, i32),
    name: String,
    hertz: f64,
}

pub fn record(number: usize, name: String, size: (f64, f64), percent: f64, hertz: f64, main: bool) -> Record {
    Record::from([
        ("id".into(), Val::Num(number as f64)),
        ("number".into(), Val::Num(number as f64)),
        ("name".into(), Val::Text(name)),
        ("main".into(), Val::Flag(main)),
        ("width".into(), Val::Num(size.0)),
        ("height".into(), Val::Num(size.1)),
        ("scale".into(), Val::Num(percent)),
        ("hertz".into(), if hertz > 0.0 { Val::Num(hertz) } else { Val::Nothing }),
        // `controls::light` knows more.
        ("brightness".into(), Val::Nothing),
        ("picked".into(), Val::Flag(false)),
    ])
}

/// In the order in which skins count them.
fn records(screens: &[Screen], outputs: &[Output]) -> Vec<Record> {
    let one = |(i, s): (usize, &Screen)| {
        let r = s.full;
        // Two that show the same picture have one place. The first one speaks for both.
        let its = outputs.iter().find(|o| o.at == (r.left, r.top));
        let name = its.map(|o| o.name.clone()).filter(|n| !n.is_empty());
        let size = ((r.right - r.left) as f64, (r.bottom - r.top) as f64);
        let percent = (s.scale * 100.0).round() as f64;
        let hertz = its.map_or(0.0, |o| o.hertz.round());
        record(i + 1, name.unwrap_or(format!("Screen {}", i + 1)), size, percent, hertz, s.primary)
    };
    screens.iter().enumerate().map(one).collect()
}

fn outputs() -> Vec<Output> {
    unsafe {
        let which = QDC_ONLY_ACTIVE_PATHS;
        let (mut n, mut m) = (0, 0);
        if GetDisplayConfigBufferSizes(which, &mut n, &mut m).is_err() {
            return vec![];
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
        // One that was plugged in since then does not fit. Windows tells us about it, and we ask again.
        let done =
            QueryDisplayConfig(which, &mut n, paths.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None).is_ok();
        paths.truncate(if done { n as usize } else { 0 });
        modes.truncate(m as usize);
        let one = |p: &DISPLAYCONFIG_PATH_INFO| {
            let mode = modes.get(p.sourceInfo.Anonymous.modeInfoIdx as usize)?;
            if mode.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
                return None;
            }
            let POINTL { x, y } = mode.Anonymous.sourceMode.position;
            let rate = p.targetInfo.refreshRate;
            let hertz = rate.Numerator as f64 / rate.Denominator.max(1) as f64;
            Some(Output { at: (x, y), name: name(p), hertz })
        };
        paths.iter().filter_map(one).collect()
    }
}

/// Empty when the screen does not say.
fn name(p: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut ask = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    ask.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    ask.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    (ask.header.adapterId, ask.header.id) = (p.targetInfo.adapterId, p.targetInfo.id);
    if unsafe { DisplayConfigGetDeviceInfo(&mut ask.header) } != 0 {
        return String::new();
    }
    let long = ask.monitorFriendlyDeviceName.iter().position(|c| *c == 0).unwrap_or(0);
    let name = String::from_utf16_lossy(&ask.monitorFriendlyDeviceName[..long]);
    if name.is_empty() && ask.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL {
        return "Built-in screen".into();
    }
    name.trim().into()
}

impl App {
    pub fn learn_screens(&mut self) {
        let old = std::mem::replace(&mut self.data.screens, records(&self.screens, &outputs()));
        self.forget_lost_light();
        self.show_light();
        if old != self.data.screens {
            self.look_again(|n| n.screens || n.brightness);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens;
    use windows::Win32::Foundation::RECT;

    #[test]
    fn each_screen_gets_what_its_output_says() {
        let one = |left, scale, primary| {
            let full = RECT { left, top: 0, right: left + 1920, bottom: 1080 };
            Screen { id: 1, name: 1, full, work: full, scale, primary }
        };
        let out = |x, name: &str, hertz: f64| Output { at: (x, 0), name: name.into(), hertz };
        let all = [one(-1920, 1.0, false), one(0, 1.25, true), one(1920, 1.0, false)];
        let outs = [out(0, "Big", 143.97), out(-1920, "", 60.0), out(0, "The same picture", 60.0)];
        let got = records(&all, &outs);
        let of = |i: usize| ["number", "name", "main", "width", "scale", "hertz"].map(|n| got[i][n].show());
        assert_eq!(of(0), ["1", "Screen 1", "no", "1920", "100", "60"]);
        assert_eq!(of(1), ["2", "Big", "yes", "1920", "125", "144"]);
        assert_eq!(of(2), ["3", "Screen 3", "no", "1920", "100", "–"]);
        assert!(reshell_skin::SCREEN_FIELDS.iter().all(|f| got[0].contains_key(*f)));
    }

    #[test]
    fn windows_knows_every_screen_that_is_there() {
        let (all, outs) = (screens::list(), outputs());
        if !outs.is_empty() {
            assert!(all.iter().all(|s| outs.iter().any(|o| o.at == (s.full.left, s.full.top))));
        }
    }
}
