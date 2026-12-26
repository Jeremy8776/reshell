//! The message that a skin could not be used. It belongs to the program: no skin can restyle, move or
//! hide it, so it stays readable whatever the skin does.
use crate::view::attach;
use crate::screens::Screen;
use crate::window::{self, Window};
use reshell_skin::{Layer as Pile, Problems, Rect, rect};
use smooth_compose::{Align, Gfx, Layer, TextStyle};
use smooth_shapes::color::{Color, rgb};
use std::rc::Rc;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
use windows::core::*;

const WIDTH: f32 = 520.0;
const PAD: f32 = 16.0;
const MOST: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    title: String,
    help: String,
    lines: Vec<String>,
}

impl Message {
    /// `file` is how the person knows the file; `ever` says whether a version of it was in use before.
    pub fn refused(file: &str, p: &Problems, ever: bool) -> Message {
        let mut lines: Vec<String> = p.0.iter().take(MOST).map(|p| p.to_string()).collect();
        if p.0.len() > MOST {
            lines.push(format!("and {} more", p.0.len() - MOST));
        }
        let shown = if ever { "the last good version" } else { "the built-in skin" };
        Message {
            title: format!("{file} was not applied"),
            help: format!("Still showing {shown}. Fix this and save again:"),
            lines,
        }
    }
    /// A script that was stopped. The rest goes on.
    pub fn stopped(file: &str, panel: &str, p: &Problems) -> Message {
        Message {
            title: format!("The script of \"{panel}\" was stopped"),
            help: format!("The panel keeps its last content, all others go on. Change {file} and save:"),
            lines: p.0.iter().take(MOST).map(|p| p.to_string()).collect(),
        }
    }
    pub fn font_missing(file: &str, font: &str) -> Message {
        Message {
            title: format!("The font \"{font}\" is not installed"),
            help: format!("Using the Windows font instead. Change font at the top of {file}."),
            lines: vec![],
        }
    }
    pub fn text(&self) -> String {
        let mut s = format!("{}. {}", self.title, self.help);
        for l in &self.lines {
            s.push_str("\n  ");
            s.push_str(l);
        }
        s
    }
}

pub struct Notice {
    window: Window,
    layer: Layer,
    _target: DesktopWindowTarget,
}

impl Notice {
    /// `beside` is a panel at an edge of that screen, in device-independent pixels of its usable part.
    pub fn show(gfx: &Rc<Gfx>, m: &Message, screen: &Screen, beside: Option<Rect>) -> Result<Notice> {
        let window = window::glass_window(Pile::Top)?;
        let layer = gfx.layer()?;
        let target = attach(gfx, &window, &layer.visual.cast()?, false)?;
        let n = Notice { window, layer, _target: target };
        n.fill(gfx, m, screen, beside)?;
        window::show(&n.window, true);
        Ok(n)
    }

    pub fn fill(&self, gfx: &Rc<Gfx>, m: &Message, screen: &Screen, beside: Option<Rect>) -> Result<()> {
        let area = screen.area();
        let w = WIDTH.min(area.0 - 16.0);
        let style = |size, weight, color| TextStyle { size, weight, align: Align::Left, color, wrap: true };
        let mut texts = vec![
            (m.title.as_str(), style(15.0, 600, rgb(0xffffff))),
            (m.help.as_str(), style(13.0, 400, rgb(0xc8c8d0))),
        ];
        texts.extend(m.lines.iter().map(|l| (l.as_str(), style(13.0, 400, rgb(0xffb4ab)))));
        let room = w - 2.0 * PAD;
        let mut y = PAD;
        let placed: Vec<(&str, Rect, TextStyle)> = texts
            .into_iter()
            .map(|(t, s)| {
                let h = gfx.shared.measure(t, s.size, s.weight, Some(room)).1.ceil();
                let r = rect(PAD, y, room, h);
                y += h + 6.0;
                (t, r, s)
            })
            .collect();
        let h = (y - 6.0 + PAD).min(area.1 - 16.0);
        self.layer.paint(w, h, screen.scale, |p| {
            p.fill(p.area(), 12.0, rgb(0x1c1b1f));
            p.stroke(p.area(), 12.0, 1.0, Color::WHITE.alpha(0.2));
            for (t, r, s) in placed {
                p.text(t, r, s);
            }
        })?;
        let (x, y) = spot(area, (w, h), beside);
        let px = |v: f32| (v * screen.scale).round() as i32;
        let at = (screen.work.left + px(x), screen.work.top + px(y));
        window::place(&self.window, Pile::Top, at.0, at.1, px(w) + 1, px(h) + 1)?;
        let _ = unsafe { SetWindowTextW(self.window.0, &HSTRING::from(m.text())) };
        Ok(())
    }
}

/// Next to the panel on the side with more room, otherwise in the middle of the screen.
fn spot(area: (f32, f32), size: (f32, f32), beside: Option<Rect>) -> (f32, f32) {
    let inside = |v: f32, len: f32, most: f32| v.clamp(8.0, (most - len - 8.0).max(8.0));
    let Some(b) = beside else {
        return (
            inside((area.0 - size.0) / 2.0, size.0, area.0),
            inside((area.1 - size.1) / 2.0, size.1, area.1),
        );
    };
    let gap = 12.0;
    let (x, y) = if b.w >= b.h {
        let y = if b.cy() > area.1 / 2.0 { b.y - gap - size.1 } else { b.bottom() + gap };
        (b.cx() - size.0 / 2.0, y)
    } else {
        let x = if b.cx() > area.0 / 2.0 { b.x - gap - size.0 } else { b.right() + gap };
        (x, b.cy() - size.1 / 2.0)
    };
    (inside(x, size.0, area.0), inside(y, size.1, area.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reshell_skin::parse;

    #[test]
    fn it_stays_clear_of_the_panel_and_on_the_screen() {
        let (area, size) = ((1000.0, 600.0), (400.0, 100.0));
        let bars = [
            (300.0, 550.0, 400.0, 40.0),
            (300.0, 10.0, 400.0, 40.0),
            (10.0, 100.0, 40.0, 400.0),
            (950.0, 100.0, 40.0, 400.0),
        ];
        for (x, y, w, h) in bars {
            let b = rect(x, y, w, h);
            let (x, y) = spot(area, size, Some(b));
            assert!(x >= 8.0 && y >= 8.0 && x + size.0 <= 992.0 && y + size.1 <= 592.0);
            let apart = x + size.0 <= b.x || x >= b.right() || y + size.1 <= b.y || y >= b.bottom();
            assert!(apart, "{b:?}");
        }
    }

    #[test]
    fn it_names_file_and_line() {
        let p = parse("[panel.a]\nplace = 'up'\n").unwrap_err();
        let t = Message::refused("starter/skin.toml", &p, true).text();
        assert!(t.contains("starter/skin.toml") && t.contains("line 2") && t.contains("last good"), "{t}");
        let many = parse(&(0..9).map(|i| format!("x{i} = 1\n")).collect::<String>()).unwrap_err();
        assert!(Message::refused("f", &many, false).text().ends_with("and 4 more"));
    }
}
