//! Pictures made of lines: which SVG files a skin may show, and what of them Windows gets to see.
//!
//! An SVG file is untrusted, and the format can do far more than a picture needs: scripts, addresses, other files, letters. So
//! nothing of the file goes to Windows as it is. It is read here, strictly, and written anew from a short list of shapes and
//! settings. What is only information, such as a title or the notes of a drawing program, is left out. What would change the
//! picture and is not in the list refuses the whole file, with the line, so that nobody wonders why it looks different.
//!
//! Invariants of what comes out:
//! - Only the elements in [`SHAPES`] with the settings in [`SETTINGS`]. No text, no reference except `#name` in the file.
//! - Its size, its depth and the work it makes are bounded, also when the file was made to be slow.
use crate::reader::Problem;
use std::collections::BTreeMap;

/// Bytes of a file.
pub const MOST_DRAWING: usize = 1 << 20;
pub const MOST_ELEMENTS: usize = 2000;
/// Settings of one element. Drawing programs write a few dozen.
const MOST_GIVEN: usize = 200;
pub const DEEPEST: usize = 32;
/// Every use of a cut-out makes Windows paint aside and put together again.
pub const MOST_CUTS: usize = 50;

const SHAPES: [&str; 14] = [
    "svg",
    "g",
    "defs",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
];

const SETTINGS: [&str; 41] = [
    "id",
    "transform",
    "d",
    "x",
    "y",
    "width",
    "height",
    "rx",
    "ry",
    "cx",
    "cy",
    "r",
    "x1",
    "y1",
    "x2",
    "y2",
    "points",
    "fx",
    "fy",
    "offset",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
    "clipPathUnits",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "opacity",
    "color",
    "display",
    "visibility",
    "clip-path",
    "clip-rule",
    "stop-color",
    "stop-opacity",
];

/// Only information about the drawing.
const NOTES: [&str; 3] = ["title", "desc", "metadata"];

/// Settings that change the picture and are not there, unless they say that there is nothing.
const LACKING: [&str; 9] = [
    "filter",
    "mask",
    "marker",
    "marker-start",
    "marker-mid",
    "marker-end",
    "stroke-dasharray",
    "mix-blend-mode",
    "vector-effect",
];

/// What nobody may put anywhere in the file, not even where it would be left out: the file stays on the disk, and a browser
/// would do what it says.
const NEVER: [&str; 5] = ["script", "foreignobject", "iframe", "object", "embed"];

/// As they stand in the file.
type Written<'a> = Vec<(&'a str, &'a str)>;
/// As they go to Windows.
type Attributes<'a> = Vec<(&'a str, String)>;

/// A place in the file and what is wrong there.
type Wrong = (usize, String);

/// The same picture with nothing in it that does not belong there.
pub fn drawing(bytes: &[u8]) -> Result<String, Problem> {
    let general = |message: String| Problem { file: String::new(), line: 0, column: 0, message };
    if bytes.len() > MOST_DRAWING {
        return Err(general(format!("The drawing is larger than {} KB", MOST_DRAWING >> 10)));
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| general("The drawing is not saved as UTF-8 text".into()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut walk = Walk {
        text,
        at: 0,
        out: String::new(),
        open: vec![],
        notes: 0,
        seen: 0,
        cuts: 0,
        links: BTreeMap::new(),
    };
    walk.all().map(|()| walk.out).map_err(|(at, message)| {
        let before = &text.as_bytes()[..at.min(text.len())];
        Problem { line: before.iter().filter(|b| **b == b'\n').count() + 1, ..general(message) }
    })
}

/// Whether this is the name of a drawing.
pub fn is_drawing(name: &str) -> bool {
    name.len() > 4 && name.to_ascii_lowercase().ends_with(".svg")
}

struct Walk<'a> {
    text: &'a str,
    at: usize,
    out: String,
    /// The elements around this place, and whether each of them is written.
    open: Vec<(&'a str, bool)>,
    /// So many of them are only notes, or in one.
    notes: usize,
    seen: usize,
    cuts: usize,
    /// Which gradient goes on from which, and where that is said.
    links: BTreeMap<String, (String, usize)>,
}

impl<'a> Walk<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    /// Past the next `end`.
    fn skip(&mut self, end: &str) -> Result<(), Wrong> {
        let from = self.at;
        match self.rest().find(end) {
            Some(n) => self.at += n + end.len(),
            None => return Err((from, format!("this has no end: \"{end}\" is missing"))),
        }
        Ok(())
    }

    fn all(&mut self) -> Result<(), Wrong> {
        if self.rest().starts_with("<?xml ") {
            self.skip("?>")?;
        }
        loop {
            let from = self.at;
            let Some(n) = self.rest().find('<') else {
                let more = !self.rest().trim().is_empty();
                return match self.open.last() {
                    Some((name, _)) => Err((self.text.len(), format!("<{name}> has no end"))),
                    None if self.seen == 0 || more => Err((from, "this is no SVG drawing".into())),
                    None => self.rings(),
                };
            };
            // Text between elements is nothing that can be seen here, and only right inside something.
            if self.open.is_empty() && !self.rest()[..n].trim().is_empty() {
                return Err((from, "this is no SVG drawing".into()));
            }
            self.at += n;
            let at = self.at;
            let rest = self.rest();
            if rest.starts_with("<!--") {
                self.skip("-->")?;
            } else if rest.starts_with("<!") {
                let what = "only shapes are allowed here, and no DOCTYPE, ENTITY or CDATA. Take this out";
                return Err((at, what.into()));
            } else if rest.starts_with("<?") {
                return Err((
                    at,
                    "instructions such as <?xml-stylesheet?> are not allowed. Take this out".into(),
                ));
            } else if rest.starts_with("</") {
                self.close()?;
            } else {
                self.element()?;
            }
        }
    }

    fn name(&mut self) -> &'a str {
        let rest = self.rest();
        let good = |c: char| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.');
        let end = rest.find(|c| !good(c)).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }
    fn blank(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches([' ', '\t', '\r', '\n']).len();
    }

    fn close(&mut self) -> Result<(), Wrong> {
        let at = self.at;
        self.at += 2;
        let name = self.name();
        self.blank();
        if !self.rest().starts_with('>') {
            return Err((at, "this end is not written as </name>".into()));
        }
        self.at += 1;
        match self.open.pop() {
            Some((open, written)) if open == name => {
                if written {
                    self.out += &format!("</{name}>");
                } else {
                    self.notes -= 1;
                }
                Ok(())
            }
            Some((open, _)) => Err((at, format!("</{name}> stands where </{open}> should be"))),
            None => Err((at, format!("</{name}> ends something that never began"))),
        }
    }

    fn element(&mut self) -> Result<(), Wrong> {
        let at = self.at;
        self.at += 1;
        let name = self.name();
        let local = name.rsplit(':').next().unwrap_or(name);
        self.seen += 1;
        if self.seen > MOST_ELEMENTS {
            return Err((at, format!("there are more than {MOST_ELEMENTS} shapes in it")));
        }
        if self.open.len() >= DEEPEST {
            return Err((at, format!("shapes can be at most {DEEPEST} deep inside each other")));
        }
        if name.is_empty() {
            return Err((at, "a < that begins no shape".into()));
        }
        if NEVER.contains(&&local.to_ascii_lowercase()[..]) {
            return Err((
                at,
                format!("<{name}> is not allowed. A drawing does nothing, it is only looked at"),
            ));
        }
        let root = self.open.is_empty();
        if root && (name != "svg" || self.seen > 1) {
            return Err((at, "this is no SVG drawing: it needs one <svg> around everything".into()));
        }
        let note = self.notes > 0 || name.contains(':') || NOTES.contains(&name);
        if !note && (!SHAPES.contains(&name) || name == "svg" && !root) {
            return Err((at, lacks(name)));
        }
        let (all, empty) = self.attributes(at)?;
        if note {
            if !empty {
                self.open.push((name, false));
                self.notes += 1;
            }
            return Ok(());
        }
        let in_cut = self.open.iter().any(|o| o.0 == "clipPath") || name == "clipPath";
        let mut kept = self.kept(name, &all, at)?;
        if root {
            let view = view(&all).ok_or((
                at,
                "<svg> needs a viewBox, such as viewBox=\"0 0 24 24\", or a width and a height".to_string(),
            ))?;
            kept.retain(|k| !matches!(k.0, "x" | "y" | "width" | "height" | "transform"));
            kept.insert(0, ("viewBox", view));
            kept.insert(0, ("xmlns", "http://www.w3.org/2000/svg".into()));
            kept.insert(1, ("xmlns:xlink", "http://www.w3.org/1999/xlink".into()));
        }
        if kept.iter().any(|k| k.0 == "clip-path") {
            self.cuts += 1;
            if in_cut || self.cuts > MOST_CUTS {
                let what = "a clip-path cannot be used inside a <clipPath>, and not more often than";
                return Err((at, format!("{what} {MOST_CUTS} times in a drawing")));
            }
        }
        self.out += &format!("<{name}");
        for (k, v) in kept {
            self.out += &format!(" {k}=\"{v}\"");
        }
        if empty {
            self.out += "/>";
        } else {
            self.out.push('>');
            self.open.push((name, true));
        }
        Ok(())
    }

    /// All of an element as they are written, and whether it ends at once.
    fn attributes(&mut self, at: usize) -> Result<(Written<'a>, bool), Wrong> {
        let mut out: Vec<(&str, &str)> = vec![];
        loop {
            self.blank();
            let rest = self.rest();
            if rest.starts_with('>') || rest.starts_with("/>") {
                let empty = rest.starts_with('/');
                self.at += 1 + empty as usize;
                return Ok((out, empty));
            }
            let from = self.at;
            let name = self.name();
            self.blank();
            let equals = self.rest().starts_with('=');
            self.at += equals as usize;
            self.blank();
            let quote = self.rest().chars().next().filter(|q| matches!(q, '"' | '\''));
            let (true, false, Some(q)) = (equals, name.is_empty(), quote) else {
                let where_ = if rest.is_empty() { at } else { from };
                return Err((where_, "a setting must be written as name=\"value\"".into()));
            };
            self.at += 1;
            let rest = self.rest();
            let end = rest.find(q).ok_or((from, format!("the value of {name} has no end")))?;
            self.at += end + 1;
            let local = name.rsplit(':').next().unwrap_or(name).as_bytes();
            if local.len() > 2 && local[..2].eq_ignore_ascii_case(b"on") {
                return Err((
                    from,
                    format!("{name} is not allowed. A drawing does nothing, it is only looked at"),
                ));
            }
            // Each is compared with all before it.
            if out.len() == MOST_GIVEN {
                return Err((from, format!("an element can have at most {MOST_GIVEN} settings")));
            }
            if out.iter().any(|o| o.0 == name) {
                return Err((from, format!("{name} is there twice")));
            }
            out.push((name, &rest[..end]));
        }
    }

    /// Those that are written, `style` taken apart among them. What stands in a `style` counts more.
    fn kept(
        &mut self,
        element: &str,
        all: &[(&'a str, &'a str)],
        at: usize,
    ) -> Result<Attributes<'a>, Wrong> {
        let mut out: Attributes = vec![];
        let mut goes_on = None;
        let plain = all.iter().filter(|a| a.0 != "style").copied();
        let style = all.iter().filter(|a| a.0 == "style").flat_map(|a| a.1.split(';'));
        let style = style.filter_map(|p| p.split_once(':')).map(|(k, v)| (k.trim(), v));
        for (name, value) in plain.chain(style) {
            let value = value.trim().trim_end_matches("!important").trim();
            if name.rsplit(':').next() == Some("href") {
                let gradient = matches!(element, "linearGradient" | "radialGradient");
                let to = value.strip_prefix('#').filter(|n| gradient && is_name(n));
                let to = to.ok_or((
                    at,
                    format!("<{element}> cannot refer to \"{}\". Only a gradient can go on from another one in the same file, as \"#name\"", short(value)),
                ))?;
                goes_on = Some(to);
                // Direct2D passes over a plain href.
                put(&mut out, "xlink:href", format!("#{to}"));
                continue;
            }
            if LACKING.contains(&name) && !matches!(value, "" | "none" | "normal") {
                let instead = "Turn it into plain shapes in your drawing program";
                return Err((at, format!("{name} is not supported. {instead}")));
            }
            if !SETTINGS.contains(&name) {
                continue;
            }
            put(&mut out, name, clean(name, value).map_err(|e| (at, e))?);
        }
        // By the name that Windows gets, or a ring could hide behind another way to write it.
        if let (Some(to), Some((_, id))) = (goes_on, out.iter().find(|a| a.0 == "id"))
            && self.links.insert(id.clone(), (to.into(), at)).is_some()
        {
            return Err((
                at,
                format!("two gradients have the name {id}, so nobody can tell which one is meant"),
            ));
        }
        Ok(out)
    }

    /// Gradients that go on from each other in a ring would never end.
    fn rings(&self) -> Result<(), Wrong> {
        for (mut to, at) in self.links.values().map(|l| (&l.0, l.1)) {
            let mut steps = 0;
            while let Some((next, _)) = self.links.get(to) {
                steps += 1;
                if steps > 16 {
                    return Err((
                        at,
                        "too many gradients go on from each other, or they go round in a ring".into(),
                    ));
                }
                to = next;
            }
        }
        Ok(())
    }
}

fn put<'a>(all: &mut Attributes<'a>, name: &'a str, value: String) {
    all.retain(|a| a.0 != name);
    all.push((name, value));
}

fn is_name(n: &str) -> bool {
    (1..=200).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || "_-.:".contains(c))
}

fn short(v: &str) -> String {
    v.chars().take(40).map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// A value that means nothing but itself.
fn clean(name: &str, value: &str) -> Result<String, String> {
    let wrong = || Err(format!("{name} cannot be \"{}\"", short(value)));
    if name == "id" {
        return if is_name(value) { Ok(value.into()) } else { wrong() };
    }
    if value.to_ascii_lowercase().contains("url") {
        // Windows gets nothing but the name in it: what to use when there is none is left out.
        let inner = value.strip_prefix("url(").and_then(|v| v.split_once(')')).map(|v| v.0.trim());
        let inner = inner.map(|v| v.trim_matches(['"', '\'']));
        let to = inner.and_then(|v| v.strip_prefix('#')).filter(|n| is_name(n));
        return match to.filter(|_| matches!(name, "fill" | "stroke" | "clip-path")) {
            Some(to) => Ok(format!("url(#{to})")),
            None => Err(format!("{name} refers to something outside of the drawing, which is not allowed")),
        };
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || " \t\r\n.,+-()%#".contains(c);
    if value.chars().all(plain) { Ok(value.replace(['\t', '\r', '\n'], " ")) } else { wrong() }
}

/// What part of its plane the drawing shows.
fn view(all: &[(&str, &str)]) -> Option<String> {
    let get = |name: &str| all.iter().find(|a| a.0 == name).map(|a| a.1);
    let number = |t: &str| t.trim().trim_end_matches("px").parse::<f32>().ok().filter(|n| n.abs() <= 1e6);
    let [x, y, w, h] = match get("viewBox") {
        Some(v) => {
            let all: Vec<_> =
                v.split([' ', ',', '\t', '\r', '\n']).filter(|p| !p.is_empty()).map(number).collect();
            let all: Option<Vec<f32>> = all.into_iter().collect();
            all?.try_into().ok()?
        }
        None => [0.0, 0.0, number(get("width")?)?, number(get("height")?)?],
    };
    (w > 0.0 && h > 0.0).then(|| format!("{x} {y} {w} {h}"))
}

/// Why an element refuses the file, and what to do about it.
fn lacks(name: &str) -> String {
    let how = match name {
        "text" | "tspan" | "textPath" | "font" => "Turn the letters into paths in your drawing program",
        "style" => {
            "Save the drawing with its colours at the shapes: as \"Plain SVG\" in Inkscape, or with \"Presentation Attributes\" in Illustrator"
        }
        "image" | "feImage" => "A drawing cannot bring other pictures. Use a .png for a photo",
        "use" | "symbol" => "Take the copies apart into shapes of their own in your drawing program",
        "animate" | "animateTransform" | "animateMotion" | "set" => {
            "A drawing stands still. Movement comes from the skin, such as move and rotate"
        }
        "svg" => "Only one of them can be in a file",
        _ => {
            "A drawing is made of g, path, rect, circle, ellipse, line, polyline, polygon, gradients and clipPath"
        }
    };
    format!("<{}> is not supported. {how}", short(name))
}
