//! From the skin and the session to a tree of parts as they are now: lists have their entries, and each
//! part has the settings of the states that hold. Sizes come after that, in `layout`.
use crate::condition::Cond;
use crate::entry::{App, Entry, Program, Thing};
use crate::feed::{Answer, Fed};
use crate::long::{Long, MOST_MADE, Rows, fits};
use crate::props::{Props, Size};
use crate::session::Session;
use crate::skin::*;
use crate::value::{Scope, Val, World};
use smooth_shapes::color::{Color, rgb};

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
    pub thing: Option<Thing<'a>>,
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
    /// The height of what is in it when it scrolls, how far it has gone, and how far it can go.
    pub tall: f32,
    pub scroll: (f32, f32),
    /// Most width a text that may shrink gets. `None`: as much as it wants.
    pub cap: Option<f32>,
    /// Left out, because there is no room.
    pub absent: bool,
    pub zoom: f32,
    /// More entries than there are children: see `long.rs`. And how they lie.
    pub long: Option<Long<'a>>,
    pub rows: Option<Rows>,
    /// It comes and goes because somebody scrolls, and not because anything has changed.
    pub steady: bool,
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
    screen: isize,
    path: Vec<Step<'a>>,
    /// The entries of trees, and how much further in each level of them stands.
    indents: Vec<(usize, f32)>,
}

/// Where a part stands among its neighbours in a list.
#[derive(Clone, Copy)]
struct Place {
    first: bool,
    last: bool,
    picked: bool,
}
type Turn = Option<Place>;

impl Place {
    fn of(i: usize, n: usize, picked: Option<usize>) -> Turn {
        Some(Place { first: i == 0, last: i + 1 == n, picked: picked == Some(i) })
    }
}

impl<'a> Builder<'a> {
    pub fn new(
        skin: &'a Skin,
        session: &'a Session,
        world: &'a World<'a>,
        panel: usize,
        screen: isize,
    ) -> Self {
        let key = format!("{}@{screen}", skin.panels[panel].name);
        let indents = crate::branches::indents(skin);
        Builder { skin, session, world, panel, key, screen, path: vec![], indents }
    }

    /// What the sources say in this panel.
    pub fn fed(&self) -> &'a Fed {
        self.session.fed_of(&self.skin.panels[self.panel].name)
    }

    fn scope(&self, item: Option<Entry<'a>>) -> Scope<'a> {
        Scope {
            world: self.world,
            my: &self.session.my,
            ask: &self.session.ask,
            fed: self.fed(),
            item,
            more: 0,
        }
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
                    "focus" => any(&s.focused().map(String::from)),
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
            ("first", t) => return t.is_some_and(|t| t.first),
            ("last", t) => return t.is_some_and(|t| t.last),
            ("picked", t) => return t.is_some_and(|t| t.picked),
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
            "focus" => on(&s.focused().map(String::from)),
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
        let item = self.session.about(&panel.name, self.world);
        let scope = self.scope(item);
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
        let kids = self.kids(&open, panel.flow, letters, item, None);
        let count = kids.len();
        let glides = self.glides(&panel.glide, &kids, &|i| Place::of(i, count, None));
        Root { key: self.key.clone(), now, open, scope, flow: panel.flow, kids, glides, closed_look }
    }

    fn kids(
        &mut self,
        p: &Props,
        flow: Flow,
        l: Letters,
        item: Option<Entry<'a>>,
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
        item: Option<Entry<'a>>,
        turn: Turn,
        more: usize,
    ) -> Inst<'a> {
        let part = &self.skin.parts[index];
        let holder = self.path.last().map_or(&self.key, |s| &s.key);
        let key = format!("{holder}/{piece}");
        self.path.push(Step { name: &part.name, key: key.clone() });
        let scope = Scope { more, ..self.scope(item) };
        let mut props = self.resolve(&part.base, &part.when, &scope, turn);
        let indent = self.indents.iter().find(|i| i.0 == index).map(|i| i.1);
        if let (Some(by), Some(Val::Num(level))) = (indent, item.map(|i| i.get("level"))) {
            props.padding.get_or_insert_default()[3] += level as f32 * by;
        }
        let l = letters(&props, l, &scope, self.skin);
        let flow = match &part.kind {
            Kind::Holder(f) => *f,
            Kind::List { flow: Some(f), .. } => *f,
            _ => around,
        };
        let picked = self.session.picks.get(&key).copied().unwrap_or(0);
        let (kids, long) = match &part.kind {
            Kind::List { .. } => self.entries(part, &props, flow, l, picked),
            Kind::Holder(_) => (self.kids(&props, flow, l, item, turn), None),
            _ => (vec![], None),
        };
        // The part that says that nothing was found is no entry, and cannot be picked.
        let entry = |k: &Inst| matches!(part.kind, Kind::List { find: Some(_), each, .. } if k.index == each);
        let picked = kids.first().is_some_and(entry).then(|| picked.min(kids.len() - 1));
        let count = kids.len();
        let glides = self.glides(&part.glide, &kids, &|i| Place::of(i, count, picked));
        self.path.pop();
        Inst {
            key,
            index,
            part,
            width: props.width.clone(),
            props,
            letters: l,
            scope,
            thing: item.and_then(|i| i.thing()),
            flow,
            kids,
            glides,
            size: (0.0, 0.0),
            at: (0.0, 0.0),
            lines: vec![],
            tall: 0.0,
            scroll: (0.0, 0.0),
            cap: None,
            absent: false,
            zoom: 1.0,
            long,
            rows: None,
            steady: false,
        }
    }

    /// The entries of a list. Of a long one only the first, to be measured, and what the others are made from.
    fn entries(
        &mut self,
        list: &'a Part,
        props: &Props,
        flow: Flow,
        l: Letters,
        picked: usize,
    ) -> (Vec<Inst<'a>>, Option<Long<'a>>) {
        let Kind::List { of, each, heads, none, find, most, .. } = &list.kind else { return (vec![], None) };
        let session: &'a Session = self.session;
        let world: &'a World<'a> = self.world;
        let mut all: Vec<(String, Entry<'a>)> = match of {
            Source::Apps { pinned: true, .. } => world.pinned(),
            Source::Apps { here, recent, .. } => {
                let its = |a: &&App| !here || a.screen == self.screen;
                let mut all: Vec<_> = world.apps.iter().filter(its).collect();
                if *recent {
                    all.sort_by_key(|a| std::cmp::Reverse(a.used));
                }
                all.into_iter().map(|a| (a.id.to_string(), world.window(a))).collect()
            }
            Source::Programs(which) => {
                let all = Program::pick(world.programs, *which);
                all.into_iter().map(|p| (p.id.to_string(), Entry::Program(p))).collect()
            }
            Source::Tray => world.tray.iter().map(|t| (t.id.to_string(), Entry::Tray(t))).collect(),
            Source::Screens => {
                let all = &world.data.screens;
                crate::session::entry_ids(all).into_iter().zip(all.iter().map(Entry::Own)).collect()
            }
            Source::Data(n) => {
                let Some(answer) = self.fed().get(n) else { return (self.none(*none, flow, l), None) };
                let mut long = self.whole(answer, *each, l, find.as_deref(), (*most, picked));
                // Those that fit some letters best stand first, whatever group they are in.
                if let Some(h) = heads.filter(|_| long.order.is_none()) {
                    (long.heads, long.groups) = (Some(h), Long::groups(long.list, long.count));
                }
                if let Some(sample) = self.sample(list, props, flow, &long) {
                    return (sample, Some(long));
                }
                long.count = long.count.min(MOST_MADE);
                let all = (0..long.count).filter_map(|i| long.entry(i));
                all.map(|(id, e)| (id.to_string(), e)).collect()
            }
            Source::My(_) => {
                let all = session.records(&self.skin.panels[self.panel].name, of);
                if let Some(h) = *heads {
                    let count = all.len().min(*most);
                    let long = Long {
                        list: all,
                        files: &[],
                        ids: crate::session::entry_ids(all).into(),
                        order: None,
                        count,
                        each: *each,
                        letters: l,
                        picked: None,
                        heads: Some(h),
                        groups: Long::groups(all, count),
                    };
                    if let Some(sample) = self.sample(list, props, flow, &long) {
                        return (sample, Some(long));
                    }
                }
                crate::session::entry_ids(all).into_iter().zip(all.iter().map(Entry::Own)).collect()
            }
        };
        // The entries of a source have been looked through already.
        if let Some(name) = find.as_ref().filter(|_| !matches!(of, Source::Data(_))) {
            let typed = session.my.get(name).map(|v| v.show()).unwrap_or_default();
            let order = crate::find::ranked(all.iter().map(|e| e.1.searched()), &typed);
            all = order.into_iter().map(|i| all[i].clone()).collect();
        }
        all.truncate((*most).min(MOST_MADE));
        let n = all.len();
        if n == 0 {
            return (self.none(*none, flow, l), None);
        }
        let picked = find.as_ref().map(|_| picked.min(n - 1));
        let name = &self.skin.parts[*each].name;
        let mut out = vec![];
        for (i, (id, item)) in all.into_iter().enumerate() {
            let turn = Place::of(i, n, picked);
            out.push(self.part(*each, format!("{name}:{id}"), flow, l, Some(item), turn, 0));
        }
        (out, None)
    }

    /// The first entry of a list that is laid out as a long one, and the part above its first group. None: it is no such list.
    fn sample(&mut self, list: &Part, props: &Props, flow: Flow, long: &Long<'a>) -> Option<Vec<Inst<'a>>> {
        if !self.skin.long(&list.kind, props, flow, long) {
            return None;
        }
        let (id, e) = long.entry(0)?;
        let key = format!("{}:{id}", self.skin.parts[long.each].name);
        let first = self.part(long.each, key, flow, long.letters, Some(e), None, 0);
        let fit = fits(&first, flow, props.columns);
        fit.then(|| std::iter::once(first).chain(self.head(long, 0, long.letters)).collect())
    }

    /// What is there instead of entries.
    fn none(&mut self, none: Option<usize>, flow: Flow, l: Letters) -> Vec<Inst<'a>> {
        let part = none.map(|p| (p, self.skin.parts[p].name.clone()));
        part.map(|(p, name)| self.part(p, name, flow, l, None, None, 0)).into_iter().collect()
    }

    /// All entries of a source that a list shows. `find`: the value with the letters that they have to fit.
    fn whole(
        &self,
        a: &'a Answer,
        each: usize,
        letters: Letters,
        find: Option<&str>,
        (most, picked): (usize, usize),
    ) -> Long<'a> {
        let order = find.and_then(|n| a.found(&self.session.my.get(n).map(|v| v.show()).unwrap_or_default()));
        let count = order.as_ref().map_or(a.list.len(), |o| o.len()).min(most);
        let picked = find.filter(|_| count > 0).map(|_| picked.min(count - 1));
        Long {
            list: &a.list,
            files: &a.files,
            ids: a.ids().clone(),
            order,
            count,
            each,
            letters,
            picked,
            heads: None,
            groups: [].into(),
        }
    }

    /// The part above the group with this number.
    fn head(&mut self, long: &Long<'a>, n: usize, l: Letters) -> Option<Inst<'a>> {
        let (part, entry) = (long.heads?, long.entry(*long.groups.get(n)?)?.1);
        let name = entry.get("group").show().replace(['/', ':', '#'], "_");
        let piece = format!("{}#{name}", self.skin.parts[part].name);
        Some(self.part(part, piece, Flow::Column, l, Some(entry), None, 0))
    }

    /// Put these entries of a long list into it, and after them the parts above these groups.
    pub fn some(
        &mut self,
        list: &mut Inst<'a>,
        long: &Long<'a>,
        which: &std::collections::BTreeSet<usize>,
        heads: std::ops::Range<usize>,
    ) {
        // The way to the list, for the states of what is around it.
        let skin: &'a Skin = self.skin;
        let ends = list.key.match_indices('/').map(|m| m.0).skip(1).chain([list.key.len()]);
        let step = |end: usize| {
            let key = &list.key[..end];
            let name = crate::session::part_of(key.rsplit('/').next().unwrap_or(key));
            let part = skin.parts.iter().find(|p| p.name == name)?;
            Some(Step { name: &part.name, key: key.into() })
        };
        self.path = ends.filter_map(step).collect();
        let name = &skin.parts[long.each].name;
        let mut out = vec![];
        for i in which.iter().copied() {
            let Some((id, e)) = long.entry(i) else { continue };
            let turn = Place::of(i, long.count, long.picked);
            let key = format!("{name}:{id}");
            out.push(Inst {
                steady: long.steady(),
                ..self.part(long.each, key, list.flow, long.letters, Some(e), turn, 0)
            });
        }
        list.kids = out;
        let all: Vec<usize> = which.iter().copied().collect();
        let turn = |i: usize| all.get(i).and_then(|n| Place::of(*n, long.count, long.picked));
        list.glides = self.glides(&list.part.glide, &list.kids, &turn);
        for h in heads.filter_map(|n| self.head(long, n, long.letters)).collect::<Vec<_>>() {
            list.kids.push(Inst { steady: long.steady(), ..h });
        }
        self.path.clear();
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
    fn glides(
        &mut self,
        all: &'a [(Cond, Props)],
        kids: &[Inst<'a>],
        turn: &dyn Fn(usize) -> Turn,
    ) -> Vec<(Option<usize>, &'a Props)> {
        all.iter()
            .map(|(c, props)| {
                let at = kids.iter().enumerate().position(|(i, k)| {
                    self.path.push(Step { name: &k.part.name, key: k.key.clone() });
                    let turn = turn(i);
                    let holds = c.holds(&|of, s| self.state(of, s, turn), &k.scope);
                    self.path.pop();
                    holds
                });
                (at, props)
            })
            .collect()
    }
}

fn letters(p: &Props, l: Letters, s: &Scope, skin: &Skin) -> Letters {
    Letters {
        size: p.text_size.unwrap_or(l.size),
        weight: p.text_weight.unwrap_or(l.weight),
        color: p.color.as_ref().and_then(|c| c.get(s, &|n| skin.color(n))).unwrap_or(l.color),
    }
}
