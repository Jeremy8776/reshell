//! What in a skin is hard to read: every text, symbol and filled part against what lies below it, counted as WCAG 2 does.
//! The editor asks this while colours are changed.
//!
//! It looks at the skin alone, without a screen, so it goes through what could be there:
//! - A state is on or off, and the same one is so for everything around it and in it. So the dark text of a chosen entry is
//!   only held against the ground that a chosen entry has.
//! - Behind a panel that lets something through there can be anything, so it is tried on black and on white, or on what frosted glass
//!   makes of them.
//! - What cannot be known is left out: colours that come from a value, and what lies on a picture or on another part of a stack.
//! - A part that has more opacity in another state counts as switched off, and WCAG asks nothing of that.
use crate::build::{ACCENT, PAPER, TRACK};
use crate::check::{all_in, panel_content, parts_of};
use crate::condition::{Cond, Op, Term};
use crate::frost::Light;
use crate::lettering::LETTERS;
use crate::props::{Backdrop, Num, Paint, Props};
use crate::skin::{Flow, Kind, Panel, Skin};
use crate::value::Name;
use smooth_shapes::color::Color;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The least contrast for text, and for large text, symbols and the filled part of a meter: level AA of WCAG 2.
pub const LEAST_TEXT: f32 = 4.5;
pub const LEAST_LARGE: f32 = 3.0;
/// Text is large from this size on, or from the second when it is bold. WCAG says 18 and 14 points.
const LARGE: f32 = 24.0;
const LARGE_BOLD: f32 = 18.66;
const BOLD: u16 = 700;

// shortcut: a skin with more than this is not looked through to the end, raise them when a real skin gets there.
const MOST_LOOKS: usize = 20_000;
/// The ways in which the states of one part go together.
const MOST_WAYS: usize = 64;

/// Something that has too little contrast.
#[derive(Clone, Debug, PartialEq)]
pub struct Faint {
    /// The name of the part.
    pub part: String,
    /// From 1, the same colour, to 21, black on white.
    pub contrast: f32,
    /// What it should have.
    pub least: f32,
    /// Only on a wallpaper that is light (true) or dark. `None`: on any.
    pub on_light: Option<bool>,
    /// Only in this state, such as "hover".
    pub state: Option<String>,
    /// The colours that make it, as they are in the skin: its own first, and then all that lie below it.
    pub colors: Vec<Color>,
}

/// All of it, the hardest to read first. A part can be there more than once, with other colours.
pub fn faint(skin: &Skin) -> Vec<Faint> {
    let mut found = vec![];
    for (i, panel) in skin.panels.iter().enumerate() {
        let mut walk = Walk::new(skin, i, &mut found);
        walk.panel(panel);
    }
    found.sort_by(|a, b| (a.contrast / a.least).total_cmp(&(b.contrast / b.least)));
    found
}

fn over(top: Color, below: Color) -> Color {
    below.mix(top.alpha(1.0), top.a)
}

fn fades(c: Color, by: f32) -> Color {
    c.alpha(c.a * by)
}

/// Whether a state with these settings can change how well something is read.
fn matters(p: &Props) -> bool {
    p.background.is_some()
        || p.color.is_some()
        || p.fill.is_some()
        || p.opacity.is_some()
        || p.content.is_some()
        || p.text.is_some()
        || p.symbol.is_some()
        || p.text_size.is_some()
        || p.text_weight.is_some()
}

/// A condition with the numbers of its states and comparisons, see [`Walk::atoms`].
enum Rule {
    Is(usize),
    Not(Box<Rule>),
    And(Box<Rule>, Box<Rule>),
    Or(Box<Rule>, Box<Rule>),
}

/// Settings, each with the rule for when they hold.
type Rules<'a> = Vec<(Rule, &'a Props)>;

/// Which of the states are on, as far as that is settled.
type Pins = BTreeMap<usize, bool>;

impl Rule {
    /// Or the first state that has to be settled for it.
    fn holds(&self, pins: &Pins) -> Result<bool, usize> {
        match self {
            Rule::Is(n) => pins.get(n).copied().ok_or(*n),
            Rule::Not(r) => r.holds(pins).map(|h| !h),
            Rule::And(a, b) => match (a.holds(pins), b.holds(pins)) {
                (Ok(false), _) | (_, Ok(false)) => Ok(false),
                (Err(n), _) | (_, Err(n)) => Err(n),
                _ => Ok(true),
            },
            Rule::Or(a, b) => match (a.holds(pins), b.holds(pins)) {
                (Ok(true), _) | (_, Ok(true)) => Ok(true),
                (Err(n), _) | (_, Err(n)) => Err(n),
                _ => Ok(false),
            },
        }
    }
    fn atoms(&self, out: &mut BTreeSet<usize>) {
        match self {
            Rule::Is(n) => {
                out.insert(*n);
            }
            Rule::Not(r) => r.atoms(out),
            Rule::And(a, b) | Rule::Or(a, b) => {
                a.atoms(out);
                b.atoms(out);
            }
        }
    }
}

/// A colour that something can lie on, and whether that is so on a light wallpaper.
#[derive(Clone, Copy, PartialEq)]
struct Ground {
    light: bool,
    color: Color,
}

/// What a part gets from what is around it.
#[derive(Clone)]
struct Air {
    /// `None`: it is not known.
    ink: Option<Color>,
    /// Empty: not known.
    grounds: Vec<Ground>,
    /// The colours of the grounds as they are in the skin.
    below: Vec<Color>,
    fade: f32,
    size: f32,
    weight: u16,
    pins: Pins,
}

type Bits = [u32; 4];
fn bits(c: Color) -> Bits {
    [c.r, c.g, c.b, c.a].map(f32::to_bits)
}
/// What has been looked at: the part, its text and its grounds, and the states that something in it asks for.
type Been = (usize, Option<Bits>, Vec<(bool, Bits)>, [u32; 3], Vec<(usize, bool)>);

struct Walk<'a, 'f> {
    skin: &'a Skin,
    panel: &'a str,
    /// Every state and comparison that a condition of the panel asks for. One without a name of what it belongs to has got it.
    atoms: Vec<Cond>,
    /// For each part the conditions of its states. Those that change nothing here are not there.
    when: BTreeMap<usize, Rules<'a>>,
    /// The highlights below the children of a part, or of the panel, for each child.
    glide: BTreeMap<(Option<usize>, usize), Rules<'a>>,
    /// The states that a part and everything in it asks for.
    within: BTreeMap<usize, BTreeSet<usize>>,
    been: HashSet<Been>,
    found: &'f mut Vec<Faint>,
}

impl<'a, 'f> Walk<'a, 'f> {
    fn new(skin: &'a Skin, panel: usize, found: &'f mut Vec<Faint>) -> Self {
        let its = &skin.panels[panel];
        let mut w = Walk {
            skin,
            panel: &its.name,
            atoms: vec![],
            when: BTreeMap::new(),
            glide: BTreeMap::new(),
            within: BTreeMap::new(),
            been: HashSet::new(),
            found,
        };
        w.glides(None, &its.glide, panel_content(its));
        let parts = parts_of(skin, panel);
        for i in &parts {
            let part = &skin.parts[*i];
            let rules = w.rules(&part.when, &part.name);
            w.when.insert(*i, rules);
            w.glides(Some(*i), &part.glide, crate::check::inside(skin, *i).into_iter());
        }
        for i in &parts {
            let all = all_in(skin, vec![*i]);
            let mut out = BTreeSet::new();
            all.iter().flat_map(|p| &w.when[p]).for_each(|r| r.0.atoms(&mut out));
            let glides = w.glide.iter().filter(|g| g.0.0.is_some_and(|p| all.contains(&p)));
            glides.flat_map(|g| g.1).for_each(|r| r.0.atoms(&mut out));
            w.within.insert(*i, out);
        }
        w
    }

    fn glides(&mut self, of: Option<usize>, all: &'a [(Cond, Props)], kids: impl Iterator<Item = usize>) {
        if all.is_empty() {
            return;
        }
        for kid in kids.collect::<BTreeSet<_>>() {
            let rules = self.rules(all, &self.skin.parts[kid].name);
            self.glide.insert((of, kid), rules);
        }
    }

    fn rules(&mut self, all: &'a [(Cond, Props)], of: &str) -> Rules<'a> {
        all.iter().filter(|w| matters(&w.1)).map(|(c, p)| (self.rule(c, of), p)).collect()
    }

    fn rule(&mut self, c: &Cond, of: &str) -> Rule {
        let atom = match c {
            Cond::Not(c) => return Rule::Not(Box::new(self.rule(c, of))),
            Cond::And(a, b) => return Rule::And(Box::new(self.rule(a, of)), Box::new(self.rule(b, of))),
            Cond::Or(a, b) => return Rule::Or(Box::new(self.rule(a, of)), Box::new(self.rule(b, of))),
            Cond::Compare(a, Op::Differs, b) => {
                let same = Cond::Compare(a.clone(), Op::Same, b.clone());
                return Rule::Not(Box::new(self.rule(&same, of)));
            }
            Cond::State(whose, s) => match &s[..] {
                "closed" => {
                    let open = Cond::State(whose.clone(), "open".into());
                    return Rule::Not(Box::new(self.rule(&open, of)));
                }
                "open" => Cond::State(Some(whose.as_deref().unwrap_or(self.panel).into()), s.clone()),
                // They belong to the entry of the list, for everything in it.
                "first" | "last" | "picked" => Cond::State(None, s.clone()),
                _ => Cond::State(Some(whose.as_deref().unwrap_or(of).into()), s.clone()),
            },
            _ => c.clone(),
        };
        let at = self.atoms.iter().position(|a| *a == atom).unwrap_or_else(|| {
            self.atoms.push(atom);
            self.atoms.len() - 1
        });
        Rule::Is(at)
    }

    /// Settle a state. A value that is one word is not another one as well.
    fn pin(&self, pins: &mut Pins, atom: usize, on: bool) {
        pins.insert(atom, on);
        if let Cond::Compare(Term::Name(n), Op::Same, Term::Fixed(v)) = &self.atoms[atom]
            && on
        {
            for (i, a) in self.atoms.iter().enumerate() {
                if matches!(a, Cond::Compare(Term::Name(m), Op::Same, Term::Fixed(w)) if m == n && w != v) {
                    pins.insert(i, false);
                }
            }
        }
    }

    /// Whether it says something about the entry of a list, so that it is another matter in the next list.
    fn of_entry(&self, atom: usize) -> bool {
        let mut its = matches!(&self.atoms[atom], Cond::State(None, _));
        self.atoms[atom].visit(&mut |s| its |= matches!(s, Err(Name::Item(_))));
        its
    }

    /// Every way in which these rules can hold or not, and which settings are laid over then. All off comes first.
    fn ways(&self, rules: &[(Rule, &'a Props)], pins: &Pins) -> Vec<(Pins, Vec<&'a Props>)> {
        let (mut todo, mut out) = (vec![pins.clone()], vec![]);
        while let Some(pins) = todo.pop().filter(|_| out.len() < MOST_WAYS) {
            let open = rules.iter().find_map(|r| r.0.holds(&pins).err());
            if let Some(atom) = open {
                for on in [true, false] {
                    let mut more = pins.clone();
                    self.pin(&mut more, atom, on);
                    todo.push(more);
                }
                continue;
            }
            let laid = rules.iter().filter(|r| r.0.holds(&pins) == Ok(true)).map(|r| r.1).collect();
            out.push((pins, laid));
        }
        out
    }

    fn panel(&mut self, panel: &'a Panel) {
        let open = self.rule(&Cond::State(None, "open".into()), &panel.name);
        let rules = self.rules(&panel.when, &panel.name);
        let mut pins = Pins::new();
        if let Rule::Is(open) = open {
            self.pin(&mut pins, open, true);
        }
        let tint = match panel.base.background {
            Some((Paint::Is(top), _)) => top,
            _ => PAPER,
        };
        let frosted = panel.base.backdrop == Some(Backdrop::Frost);
        let [dark, light] = if frosted { Light::behind(tint).ends() } else { [0.0, 1.0] };
        let air = Air {
            ink: Some(LETTERS.color),
            grounds: [(false, dark), (true, light)]
                .map(|(light, v)| Ground { light, color: Color { r: v, g: v, b: v, a: 1.0 } })
                .into(),
            below: vec![],
            fade: 1.0,
            size: LETTERS.size,
            weight: LETTERS.weight,
            pins,
        };
        for (pins, laid) in self.ways(&rules, &air.pins) {
            let paper = Some((Paint::Is(PAPER), Paint::Is(PAPER)));
            let Some((p, air)) = settle((&panel.base, &panel.when), &laid, &air, pins, paper) else {
                continue;
            };
            self.kids(None, &p, panel.flow, &air);
        }
    }

    fn part(&mut self, i: usize, around: Flow, air: &Air) {
        let key = (
            i,
            air.ink.map(bits),
            air.grounds.iter().map(|g| (g.light, bits(g.color))).collect(),
            [air.fade.to_bits(), air.size.to_bits(), air.weight as u32],
            air.pins.iter().filter(|p| self.within[&i].contains(p.0)).map(|p| (*p.0, *p.1)).collect(),
        );
        if self.been.len() >= MOST_LOOKS || !self.been.insert(key) {
            return;
        }
        let part = &self.skin.parts[i];
        for (pins, laid) in self.ways(&self.when[&i], &air.pins) {
            let track = matches!(part.kind, Kind::Meter { .. } | Kind::Slider(_));
            let back = track.then_some((Paint::Is(TRACK), Paint::Is(TRACK)));
            let Some((p, air)) = settle((&part.base, &part.when), &laid, air, pins, back) else { continue };
            self.judge(&part.name, &part.kind, &p, &air);
            match &part.kind {
                Kind::Holder(flow) => self.kids(Some(i), &p, *flow, &air),
                Kind::List { each, more, heads, none, flow, .. } => {
                    let mut air = air;
                    air.pins.retain(|p, _| !self.of_entry(*p));
                    let flow = flow.unwrap_or(around);
                    self.kid(Some(i), *each, flow, &air);
                    // The others are no entries, so none of them is the first or the one that is picked.
                    for (n, _) in
                        self.atoms.iter().enumerate().filter(|a| matches!(a.1, Cond::State(None, _)))
                    {
                        air.pins.insert(n, false);
                    }
                    for kid in [*more, *heads, *none].into_iter().flatten() {
                        self.kid(Some(i), kid, flow, &air);
                    }
                }
                _ => {}
            }
        }
    }

    fn kids(&mut self, of: Option<usize>, p: &Props, flow: Flow, air: &Air) {
        let mut air = air.clone();
        for kid in p.content.iter().flat_map(|c| c.iter().copied()) {
            self.kid(of, kid, flow, &air);
            // shortcut: what is on top of something else in a stack is left out, until places are known here.
            if flow == Flow::Stack && self.covers(kid) {
                air.grounds.clear();
            }
        }
    }

    /// Whether something could be on it.
    fn covers(&self, part: usize) -> bool {
        all_in(self.skin, vec![part]).into_iter().any(|i| {
            let part = &self.skin.parts[i];
            let paints = std::iter::once(&part.base).chain(part.when.iter().map(|w| &w.1));
            !matches!(part.kind, Kind::Text | Kind::Holder(_) | Kind::List { .. } | Kind::Space)
                || paints.into_iter().any(|p| p.background.is_some())
        })
    }

    /// One child, on the highlights that can be below it.
    fn kid(&mut self, of: Option<usize>, kid: usize, flow: Flow, air: &Air) {
        let ways = match self.glide.get(&(of, kid)) {
            Some(rules) => self.ways(rules, &air.pins),
            None => return self.part(kid, flow, air),
        };
        for (pins, laid) in ways {
            let mut on = Air { pins, ..air.clone() };
            for p in laid {
                lay_ground(&mut on, p.background.as_ref().unwrap_or(&(Paint::Is(TRACK), Paint::Is(TRACK))));
            }
            self.part(kid, flow, &on);
        }
    }

    fn judge(&mut self, name: &str, kind: &Kind, p: &Props, air: &Air) {
        if let Kind::Graph(_) = kind {
            let all = crate::graph::paints(p);
            if all.is_empty() {
                self.compare(name, Some(ACCENT), LEAST_LARGE, air);
            }
            for paint in all {
                if let Paint::Is(c) = paint {
                    self.compare(name, Some(*c), LEAST_LARGE, air);
                }
            }
            return;
        }
        let large = air.size >= LARGE || air.size >= LARGE_BOLD && air.weight >= BOLD;
        let text = if large { LEAST_LARGE } else { LEAST_TEXT };
        let (ink, least) = match kind {
            Kind::Text if p.text.is_some() => (air.ink, text),
            Kind::Field(_) => (air.ink, text),
            Kind::Icon { window: false, .. } if p.symbol.is_some() => (air.ink, LEAST_LARGE),
            Kind::Meter { .. } | Kind::Slider(_) => match &p.fill {
                None => (Some(ACCENT), LEAST_LARGE),
                Some(Paint::Is(c)) => (Some(*c), LEAST_LARGE),
                Some(Paint::Live(_)) => return,
            },
            _ => return,
        };
        self.compare(name, ink, least, air);
    }

    /// Something in this colour, and what it lies on.
    fn compare(&mut self, name: &str, ink: Option<Color>, least: f32, air: &Air) {
        // One that is not there at all is left out on purpose.
        let Some(ink) = ink.filter(|i| i.a > 0.0) else { return };
        let on = |light: bool| {
            let its = air.grounds.iter().filter(|g| g.light == light).map(|g| g.color);
            its.map(|g| over(fades(ink, air.fade), g).contrast(g)).reduce(f32::min)
        };
        let (Some(dark), Some(light)) = (on(false), on(true)) else { return };
        let contrast = dark.min(light);
        if contrast >= least {
            return;
        }
        let state = air.pins.iter().filter(|p| *p.1).find_map(|p| match &self.atoms[*p.0] {
            Cond::State(_, s) if s != "open" => Some(s.clone()),
            _ => None,
        });
        let colors = std::iter::once(ink).chain(air.below.iter().copied()).collect();
        let on_light = (dark.max(light) >= least).then_some(light < dark);
        let new = Faint { part: name.into(), contrast, least, on_light, state, colors };
        match self.found.iter_mut().find(|f| f.part == new.part && f.colors == new.colors) {
            Some(old) if new.contrast / new.least < old.contrast / old.least => *old = new,
            Some(_) => {}
            None => self.found.push(new),
        }
    }
}

/// The settings that hold, and what is around the children then. `None`: nobody can see it, or it is switched off.
fn settle(
    (base, when): (&Props, &[(Cond, Props)]),
    laid: &[&Props],
    air: &Air,
    pins: Pins,
    back: Option<(Paint, Paint)>,
) -> Option<(Props, Air)> {
    let mut p = base.clone();
    laid.iter().for_each(|l| p.lay(l));
    let solid = |p: &Props| match p.opacity {
        Some(Num::Is(n)) => n,
        _ => 1.0,
    };
    let opacity = solid(&p);
    let most = when.iter().filter(|w| w.1.opacity.is_some()).map(|w| solid(&w.1)).fold(solid(base), f32::max);
    if opacity <= 0.0 || opacity < most {
        return None;
    }
    let ink = match &p.color {
        None => air.ink,
        Some(Paint::Is(c)) => Some(*c),
        Some(Paint::Live(_)) => None,
    };
    let mut air = Air {
        ink,
        // Text on a ground of its own fades a little less than this, because both do so together.
        fade: air.fade * opacity,
        size: p.text_size.unwrap_or(air.size),
        weight: p.text_weight.unwrap_or(air.weight),
        pins,
        ..air.clone()
    };
    if let Some(b) = p.background.as_ref().or(back.as_ref()) {
        lay_ground(&mut air, b);
    }
    Some((p, air))
}

/// Put a background over the grounds that there are. From top to bottom it can be two.
fn lay_ground(air: &mut Air, back: &(Paint, Paint)) {
    let (Paint::Is(top), Paint::Is(bottom)) = back else { return air.grounds.clear() };
    if top.a <= 0.0 && bottom.a <= 0.0 {
        return;
    }
    // Below one that is solid it does not matter what there is.
    if air.grounds.is_empty() && [top, bottom].iter().all(|c| fades(**c, air.fade).a >= 1.0) {
        air.grounds = [false, true].map(|light| Ground { light, color: Color::BLACK }).into();
    }
    let mut out: Vec<Ground> = vec![];
    for g in &air.grounds {
        for c in [top, bottom] {
            let new = Ground { color: over(fades(*c, air.fade), g.color), ..*g };
            if !out.contains(&new) {
                out.push(new);
            }
        }
    }
    air.grounds = out;
    for c in [top, bottom] {
        if !air.below.contains(c) {
            air.below.push(*c);
        }
    }
}
