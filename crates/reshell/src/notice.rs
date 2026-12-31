//! The message that a skin could not be used. It belongs to the program: no skin can restyle, move or
//! hide it, so it stays readable whatever the skin does.
use crate::screens::Screen;
use crate::view::attach;
use crate::window::{self, Window};
use reshell_skin::{Layer as Pile, LeftOut, Problem, Problems, Rect, rect};
use smooth_compose::{Align, Gfx, Layer, TextStyle};
use smooth_shapes::color::{Color, rgb};
use std::rc::Rc;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::Win32::Foundation::RECT;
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
    /// `file` is how the person knows the file; `instead` is a sentence about what is shown now.
    pub fn refused(file: &str, p: &Problems, instead: &str) -> Message {
        let mut lines: Vec<String> = p.0.iter().take(MOST).map(|p| p.to_string()).collect();
        if p.0.len() > MOST {
            lines.push(format!("and {} more", p.0.len() - MOST));
        }
        Message {
            title: format!("{file} was not applied"),
            help: format!("{instead} Fix this and save again:"),
            lines,
        }
    }
    /// Parts that are missing, when it looks like a slip. One that was deleted is gone from the screen as it should
    /// be, and a message about that would only be in the way: the control panel has it.
    pub fn left_out(file: &str, all: &[LeftOut]) -> Option<Message> {
        let slips = all.iter().filter(|l| l.typo).take(MOST);
        let lines: Vec<String> = slips.map(|l| l.what.to_string()).collect();
        (!lines.is_empty()).then(|| Message {
            title: format!("Something is missing in {file}"),
            help: "Everything else is shown. Fix this and save again:".into(),
            lines,
        })
    }
    /// A script that was stopped. The rest goes on.
    pub fn stopped(file: &str, panel: &str, p: &Problem) -> Message {
        Message {
            title: format!("The script of \"{panel}\" in {file} was stopped"),
            help: format!("The panel keeps its last content, all others go on. Change {} and save:", p.file),
            lines: vec![p.to_string()],
        }
    }
    /// `bad`: font files of the skin that cannot be used, and why. One of them may be the one.
    pub fn font_missing(file: &str, font: &str, bad: Vec<String>) -> Message {
        Message {
            title: format!("The font \"{font}\" is not here"),
            help: format!(
                "Windows does not have it, and the skin does not bring it. Using the Windows font instead. Change font in {file}, or put its file beside the skin."
            ),
            lines: bad.into_iter().take(MOST).collect(),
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
    /// Where it is, in pixels of the desktop.
    at: RECT,
}

impl Notice {
    /// `beside` is a panel at an edge of that screen, in device-independent pixels of its usable part.
    /// `others` are the messages about other skins, as [`Notice::place`] gives them.
    pub fn show(
        gfx: &Rc<Gfx>,
        m: &Message,
        screen: &Screen,
        beside: Option<Rect>,
        others: &[Rect],
    ) -> Result<Notice> {
        let window = window::glass_window(Pile::Top)?;
        let layer = gfx.layer()?;
        let target = attach(gfx, &window, &layer.visual.cast()?, false)?;
        let mut n = Notice { window, layer, _target: target, at: RECT::default() };
        n.fill(gfx, m, screen, beside, others)?;
        window::show(&n.window, true);
        Ok(n)
    }

    /// Where it is on this screen, in device-independent pixels of the usable part.
    pub fn place(&self, screen: &Screen) -> Rect {
        let ((x, y), (r, b)) =
            (screen.to_scene(self.at.left, self.at.top), screen.to_scene(self.at.right, self.at.bottom));
        rect(x, y, r - x, b - y)
    }

    pub fn fill(
        &mut self,
        gfx: &Rc<Gfx>,
        m: &Message,
        screen: &Screen,
        beside: Option<Rect>,
        others: &[Rect],
    ) -> Result<()> {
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
        let (x, y) = clear_of(spot(area, (w, h), beside), (w, h), area, others);
        let px = |v: f32| (v * screen.scale).round() as i32;
        let at = (screen.work.left + px(x), screen.work.top + px(y));
        self.at = RECT { left: at.0, top: at.1, right: at.0 + px(w) + 1, bottom: at.1 + px(h) + 1 };
        window::place(&self.window, at.0, at.1, px(w) + 1, px(h) + 1)?;
        window::lift(&self.window, Pile::Top);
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

/// Between two messages.
const APART: f32 = 8.0;

/// The same place, or the next one above or below where no other message is. Towards the middle of the screen,
/// because that is where the room is. When there is none they lie on each other.
fn clear_of(at: (f32, f32), size: (f32, f32), area: (f32, f32), others: &[Rect]) -> (f32, f32) {
    let up = at.1 + size.1 / 2.0 > area.1 / 2.0;
    let mut y = at.1;
    // Each step gets past one of them.
    for _ in others {
        let hit = others.iter().find(|o| {
            at.0 < o.right() && o.x < at.0 + size.0 && y < o.bottom() + APART && o.y < y + size.1 + APART
        });
        let Some(o) = hit else { break };
        y = if up { o.y - APART - size.1 } else { o.bottom() + APART };
    }
    let fits = y >= 0.0 && y + size.1 <= area.1;
    (at.0, if fits { y } else { at.1 })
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
    fn messages_about_several_skins_do_not_hide_each_other() {
        let (area, size) = ((1000.0, 600.0), (400.0, 100.0));
        let mut there = vec![];
        for y in [440.0, 332.0, 224.0, 116.0, 8.0] {
            let at = clear_of((300.0, 440.0), size, area, &there);
            assert_eq!(at, (300.0, y));
            there.push(rect(at.0, at.1, size.0, size.1));
        }
        assert_eq!(clear_of((300.0, 440.0), size, area, &there), (300.0, 440.0), "no room is left");
        // From the upper half downwards, and beside each other they do not mind.
        assert_eq!(clear_of((300.0, 20.0), size, area, &[rect(300.0, 20.0, 400.0, 80.0)]), (300.0, 108.0));
        assert_eq!(clear_of((300.0, 20.0), size, area, &[rect(700.0, 20.0, 300.0, 80.0)]), (300.0, 20.0));
    }

    #[test]
    fn it_names_file_and_line() {
        let p = parse("[panel.a]\nplace = 'up'\n").unwrap_err();
        let t = Message::refused("starter/skin.toml", &p, "Still showing the last good version.").text();
        assert!(t.contains("starter/skin.toml") && t.contains("line 2") && t.contains("last good"), "{t}");
        let many = parse(&(0..9).map(|i| format!("x{i} = 1\n")).collect::<String>()).unwrap_err();
        assert!(Message::refused("f", &many, "").text().ends_with("and 4 more"));
    }

    #[test]
    fn only_a_slip_is_told_on_the_screen() {
        let left_out = |content: &str| {
            let src = format!("[panel.a]\nplace = 'top'\ncontent = [{content}]\n[part.clock]\ntext = 'x'\n");
            reshell_skin::parse_telling(&src, &Default::default()).unwrap().1
        };
        let said = Message::left_out("f", &left_out("'clok'")).unwrap().text();
        assert!(said.contains("line 3") && said.contains("Did you mean \"clock\"?"), "{said}");
        assert_eq!(Message::left_out("f", &left_out("'clock', 'search'")), None, "it was deleted");
    }
}
