//! From the skin and the session to a tree of parts as they are now: lists have their entries, and each
//! part has the settings of the states that hold. Sizes come after that, in `layout`.
use crate::condition::Cond;
use crate::props::{Props, Size};
use crate::session::Session;
use crate::skin::*;
use crate::value::{App, Entry, Scope, Val, World};
use smooth_shapes::color::{Color, rgb};

/// More entries than this are not looked at.
const MOST_ENTRIES: usize = 200;

/// What holders pass on to the text in them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
}

pub const LETTERS: Letters = Letters { size: 13.0, weight: 400, color: rgb(0xf4f4f6) };

pub struct Inst<'a> {
    pub key: String,
    pub index: usize,
    pub part: &'a Part,
    pub props: Props,
    pub letters: Letters,
    pub scope: Scope<'a>,
    pub app: Option<&'a App>,
    pub flow: Flow,
    pub kids: Vec<Inst<'a>>,
    /// For each highlight: the child it is at.
    pub glides: Vec<(Option<usize>, &'a Props)>,
    /// The width its settings ask for, before the layout makes it narrower.
    pub width: Option<Size>,
    // Worked out by the layout.
    pub size: (f32, f32),
    pub at: (f32, f32),
    pub lines: Vec<(String, f32)>,
    /// Most width a text that may shrink gets. `None`: as much as it wants.
    pub cap: Option<f32>,
    /// Left out, because there is no room.
    pub absent: bool,
    pub zoom: f32,
}

/// One panel, before sizes.
pub struct Root<'a> {
    pub key: String,
    /// As it is now, and as it is when open.
    pub now: Props,
    pub open: Props,
    pub scope: Scope<'a>,
    pub flow: Flow,
    pub kids: Vec<Inst<'a>>,
    pub glides: Vec<(Option<usize>, &'a Props)>,
    /// Being closed changes something, and changes the opacity.
    pub closed_look: (bool, bool),
}

struct Step<'a> {
    name: &'a str,
    key: String,
}

pub struct Builder<'a> {
    pub skin: &'a Skin,
    pub session: &'a Session,
    pub world: &'a World<'a>,
    pub panel: usize,
    pub key: String,
    path: Vec<Step<'a>>,
}

/// Where a part stands among its neighbours in a list.
type Turn = Option<(bool, bool)>;

impl<'a> Builder<'a> {
    pub fn new(
        skin: &'a Skin,
        session: &'a Session,
        world: &'a World<'a>,
        panel: usize,
        screen: isize,
    ) -> Self {
        let key = format!("{}@{screen}", skin.panels[panel].name);
        Builder { skin, session, world, panel, key, path: vec![] }
    }

    fn scope(&self, item: Option<Entry<'a>>) -> Scope<'a> {
        Scope { world: self.world, my: &self.session.my, item, more: 0 }
    }

    fn panel_state(&self, panel: usize, state: &str) -> bool {
        let p = &self.skin.panels[panel];
        match state {
            "open" => self.session.is_open(self.skin, panel),
            "closed" => !self.session.is_open(self.skin, panel),
            // Of another panel all copies count, of this one only this copy.
            _ if panel == self.panel => self.session.is_on(&self.key, &p.name, state),
            _ => {
                let any = |k: &Option<String>| {
                    k.as_ref().is_some_and(|k| k.strip_prefix(&p.name).is_some_and(|r| r.starts_with('@')))
                };
                let s = self.session;
                match state {
                    "hover" => any(&s.hover),
                    "pressed" => any(&s.pressed),
                    "dragged" => any(&s.dragged),
                    "focus" => any(&s.focus.as_ref().map(|f| f.key.clone())),
                    _ => s.is_on(&p.name, &p.name, state),
                }
            }
        }
    }

    /// Whether a state holds for the thing at the end of the path.
    fn state(&self, of: Option<&str>, state: &str, turn: Turn) -> bool {
        if let Some(p) = of.and_then(|n| self.skin.panel(n)) {
            return self.panel_state(p, state);
        }
        match (state, turn) {
            ("open" | "closed", _) => return self.panel_state(self.panel, state),
            ("first", t) => return t.is_some_and(|t| t.0),
            ("last", t) => return t.is_some_and(|t| t.1),
            _ => {}
        }
        let step = match of {
            None => self.path.last(),
            Some(n) => self.path.iter().rev().find(|s| s.name == n),
        };
        match (step, of) {
            (Some(s), _) => self.session.is_on(&s.key, s.name, state),
            (None, None) => self.session.is_on(&self.key, &self.skin.panels[self.panel].name, state),
            // Not around this one, so any with that name will do.
            (None, Some(n)) => self.any(n, state),
        }
    }

    fn any(&self, name: &str, state: &str) -> bool {
        let on = |k: &Option<String>| {
            k.as_ref().is_some_and(|k| k.split('/').skip(1).any(|p| crate::session::part_of(p) == name))
        };
        let s = self.session;
        match state {
            "hover" => on(&s.hover),
            "pressed" => on(&s.pressed),
            "focus" => on(&s.focus.as_ref().map(|f| f.key.clone())),
            _ => s.is_on(name, name, state),
        }
    }

    fn resolve(&self, base: &Props, when: &[(Cond, Props)], scope: &Scope, turn: Turn) -> Props {
        let mut p = base.clone();
        for (c, more) in when {
            if c.holds(&|of, s| self.state(of, s, turn), scope) {
                p.lay(more);
            }
        }
        p
    }

    pub fn root(&mut self) -> Root<'a> {
        let panel = &self.skin.panels[self.panel];
        let scope = self.scope(None);
        let now = self.resolve(&panel.base, &panel.when, &scope, None);
        let own = |of: Option<&str>| of.is_none_or(|n| n == panel.name);
        let mut open = panel.base.clone();
        let mut closed_look = (false, false);
        for (c, more) in &panel.when {
            let as_open = c.holds(
                &|of, s| match s {
                    "open" if own(of) => true,
                    "closed" if own(of) => false,
                    _ => self.state(of, s, None),
                },
                &scope,
            );
            if as_open {
                open.lay(more);
            } else if c.holds(&|of, s| self.state(of, s, None), &scope) {
                closed_look.0 = true;
                closed_look.1 |= more.opacity.is_some();
            }
        }
        let letters = letters(&open, LETTERS, &scope, self.skin);
        let kids = self.kids(&open, panel.flow, letters, None, None);
        let glides = self.glides(&panel.glide, &kids);
        Root { key: self.key.clone(), now, open, scope, flow: panel.flow, kids, glides, closed_look }
    }

    fn kids(
        &mut self,
        p: &Props,
        flow: Flow,
        l: Letters,
        item: Option<Item<'a>>,
        turn: Turn,
    ) -> Vec<Inst<'a>> {
        let content = p.content.clone().unwrap_or_default();
        let mut names: Vec<usize> = vec![];
        let mut out = vec![];
        for i in content.iter().copied() {
            names.push(i);
            let n = names.iter().filter(|x| **x == i).count();
            let name = &self.skin.parts[i].name;
            let piece = if n > 1 { format!("{name}#{n}") } else { name.clone() };
            out.push(self.part(i, piece, flow, l, item, turn, 0));
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn part(
        &mut self,
        index: usize,
        piece: String,
        around: Flow,
        l: Letters,
        item: Option<Item<'a>>,
        turn: Turn,
        more: usize,
    ) -> Inst<'a> {
        let part = &self.skin.parts[index];
        let holder = self.path.last().map_or(&self.key, |s| &s.key);
        let key = format!("{holder}/{piece}");
        self.path.push(Step { name: &part.name, key: key.clone() });
        let scope = Scope { more, ..self.scope(item.map(|i| i.entry)) };
        let props = self.resolve(&part.base, &part.when, &scope, turn);
        let l = letters(&props, l, &scope, self.skin);
        let flow = match &part.kind {
            Kind::Holder(f) => *f,
            Kind::List { flow: Some(f), .. } => *f,
            _ => around,
        };
        let kids = match &part.kind {
            Kind::List { of, each, .. } => self.entries(of, *each, flow, l),
            Kind::Holder(_) => self.kids(&props, flow, l, item, turn),
            _ => vec![],
        };
        let glides = self.glides(&part.glide, &kids);
        self.path.pop();
        Inst {
            key,
            index,
            part,
            width: props.width.clone(),
            props,
            letters: l,
            scope,
            app: item.and_then(|i| i.app),
            flow,
            kids,
            glides,
            size: (0.0, 0.0),
            at: (0.0, 0.0),
            lines: vec![],
            cap: None,
            absent: false,
            zoom: 1.0,
        }
    }

    fn entries(&mut self, of: &Source, each: usize, flow: Flow, l: Letters) -> Vec<Inst<'a>> {
        let session: &'a Session = self.session;
        let world: &'a World<'a> = self.world;
        let mut all: Vec<(String, Item<'a>)> = match of {
            Source::Apps => world
                .apps
                .iter()
                .map(|app| {
                    let entry = Entry::App { app, active: world.active == Some(app.id) };
                    (app.id.to_string(), Item { entry, app: Some(app) })
                })
                .collect(),
            Source::My(name) => {
                let named = session.list(name).iter().enumerate();
                named
                    .map(|(i, r)| {
                        // An id of its own lets an entry glide when the order changes.
                        let id = match r.get("id") {
                            Some(v @ (Val::Num(_) | Val::Text(_))) => v.show(),
                            _ => format!("n{i}"),
                        };
                        (id.replace(['/', ':', '#'], "_"), Item { entry: Entry::Own(r), app: None })
                    })
                    .collect()
            }
        };
        all.truncate(MOST_ENTRIES);
        let name = &self.skin.parts[each].name;
        let last = all.len().saturating_sub(1);
        let mut used = std::collections::HashSet::new();
        let mut out = vec![];
        for (i, (id, item)) in all.into_iter().enumerate() {
            let id = if used.insert(id.clone()) { id } else { format!("{id}_{i}") };
            out.push(self.part(
                each,
                format!("{name}:{id}"),
                flow,
                l,
                Some(item),
                Some((i == 0, i == last)),
                0,
            ));
        }
        out
    }

    /// The entry that stands for those that did not fit.
    pub fn rest(&mut self, list: &Inst<'a>, more: usize, count: usize) -> Inst<'a> {
        self.path = vec![Step { name: &list.part.name, key: list.key.clone() }];
        let name = self.skin.parts[more].name.clone();
        let made = self.part(more, name, list.flow, list.letters, None, None, count);
        self.path.clear();
        made
    }

    /// The child for which the condition holds, seen from the child.
    fn glides(&mut self, all: &'a [(Cond, Props)], kids: &[Inst<'a>]) -> Vec<(Option<usize>, &'a Props)> {
        let n = kids.len();
        all.iter()
            .map(|(c, props)| {
                let at = kids.iter().enumerate().position(|(i, k)| {
                    self.path.push(Step { name: &k.part.name, key: k.key.clone() });
                    let turn = Some((i == 0, i + 1 == n));
                    let holds = c.holds(&|of, s| self.state(of, s, turn), &k.scope);
                    self.path.pop();
                    holds
                });
                (at, props)
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
pub struct Item<'a> {
    entry: Entry<'a>,
    app: Option<&'a App>,
}

fn letters(p: &Props, l: Letters, s: &Scope, skin: &Skin) -> Letters {
    Letters {
        size: p.text_size.unwrap_or(l.size),
        weight: p.text_weight.unwrap_or(l.weight),
        color: p.color.as_ref().and_then(|c| c.get(s, &|n| skin.color(n))).unwrap_or(l.color),
    }
}
