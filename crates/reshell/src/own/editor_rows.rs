//! What the page of the skin editor shows: the topics with their things on the left, and on the right the few settings of
//! one thing that belong to the topic. `editor.rs` knows what is chosen, and nothing is changed here.
use super::editor::{Editor, color_text, id_of};
use crate::words::{self as ours, say};
use reshell_skin::knobs::{self, Means, Thing};
use reshell_skin::topics::{TOPICS, Topic};
use reshell_skin::words::{self, title};
use reshell_skin::{Color, Record, Skin, Val};

fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}

/// The heading of a group of settings: a state, a spring, or one of the few groups that every part has.
fn heading(group: &str, spring: bool) -> String {
    let name = title(&group.replace("item.", "").replace("my.", ""));
    match (name.strip_prefix("When "), name.strip_prefix("Highlight: ")) {
        _ if spring => name,
        (Some(state), _) => say!("When {state}", state = state),
        (_, Some(state)) => say!("Highlight: {state}", state = state),
        _ => ours::named(&name),
    }
}

impl Editor {
    /// Everything the page shows, for the values under `my`.
    pub fn values(&mut self, skin: &Skin) -> Record {
        let thing = self.things.iter().find(|t| t.path == self.thing);
        let kind = thing.map_or("", |t| &t.kind[..]);
        let under = self.under.as_ref().and_then(|u| Some(title(u.1.last()?)));
        let mut out = Record::from([
            ("things".into(), Val::List(self.left(skin))),
            ("thing".into(), text(thing.map_or(String::new(), Editor::called))),
            ("kind".into(), text(ours::named(&words::kind(kind)))),
            ("knobs".into(), Val::List(self.rows(skin))),
            ("undo".into(), Val::Flag(self.step(true).is_some())),
            ("redo".into(), Val::Flag(self.step(false).is_some())),
            ("note".into(), text(ours::of(self.note.as_deref().unwrap_or_default()))),
            ("topic".into(), text(ours::named(self.topic.name()))),
            ("pointing".into(), Val::Flag(self.pointing)),
            ("under".into(), text(under.unwrap_or_default())),
        ]);
        let chosen = self.chosen.as_ref().and_then(|c| self.knobs.iter().find(|k| k.path == *c)).cloned();
        let is = |m: Means| chosen.as_ref().is_some_and(|k| k.means == m);
        let mut color = None;
        if let Some(k) = chosen.as_ref().filter(|_| is(Means::Color)) {
            color = skin.color(&k.shown);
            self.follow_color(color.unwrap_or(Color::WHITE));
        }
        let [h, s, l, a] = self.mix;
        for (name, v) in [("hue", h), ("strength", s), ("light", l), ("solid", a)] {
            out.insert(name.into(), Val::Num((v as f64 * 1000.0).round() / 1000.0));
        }
        let words = chosen.as_ref().filter(|_| is(Means::Choice)).map(|k| {
            let word = |w: String| {
                Record::from([
                    ("id".into(), text(&w)),
                    ("active".into(), Val::Flag(k.written.is_some() && w == k.shown)),
                    ("name".into(), text(w)),
                ])
            };
            knobs::choices(&self.text, &k.path).into_iter().map(word).collect()
        });
        // The colours have names so that others can use them. Among each other they would depend on the order.
        let named = chosen.as_ref().filter(|k| is(Means::Color) && k.path[0] != "colors").map(|k| {
            let one = |(n, c): (&String, &Color)| {
                Record::from([
                    ("id".into(), text(n)),
                    ("name".into(), text(self.color_name(n))),
                    ("color".into(), text(color_text(*c))),
                    ("active".into(), Val::Flag(*n == k.shown)),
                ])
            };
            let mut all: Vec<_> = skin.colors.iter().collect();
            all.sort_by_key(|(n, _)| words::color_rank(n));
            all.into_iter().map(one).collect::<Vec<_>>()
        });
        out.extend([
            ("coloring".into(), Val::Flag(self.topic == Topic::Colors && !skin.colors.is_empty())),
            ("picking".into(), Val::Flag(is(Means::Color))),
            ("choosing".into(), Val::Flag(is(Means::Choice))),
            ("chosen".into(), text(chosen.as_ref().map_or(String::new(), |k| self.label(k)))),
            ("pure".into(), text(Color::from_hsl(h * 360.0, 1.0, 0.5).hex())),
            ("now".into(), text(color.map_or("none".into(), color_text))),
            ("words".into(), Val::List(words.unwrap_or_default())),
            ("named".into(), Val::Flag(named.as_ref().is_some_and(|n| !n.is_empty()))),
            ("names".into(), Val::List(named.unwrap_or_default())),
        ]);
        out.extend(self.contrast(skin, is(Means::Color).then_some(color)));
        out
    }

    /// The topics, and below the open one the things that have something to say about it. The parts of a panel are only
    /// there while that panel or one of them is chosen, so the list stays short.
    fn left(&self, skin: &Skin) -> Vec<Record> {
        let mut out = vec![];
        for topic in TOPICS {
            let open = topic == self.topic && !self.folded;
            out.push(Record::from([
                ("id".into(), text(topic.name())),
                ("heading".into(), text(ours::named(topic.name()))),
                ("says".into(), text(ours::named(topic.says()))),
                ("open".into(), Val::Flag(open)),
            ]));
            if open {
                out.extend(self.below(skin));
            }
        }
        out
    }

    /// What is listed below the open topic. The colours of the whole skin come first, because they are what most people
    /// want. Those of a single panel or part are below a line that opens and closes.
    fn below(&self, skin: &Skin) -> Vec<Record> {
        let all = self.fitting(skin);
        let theme = self.topic == Topic::Colors && all.iter().any(|(t, _)| Editor::is_theme(&t.path));
        let row = |(t, more): &(&Thing, usize)| {
            let kind = match more {
                0 => ours::named(&words::kind(&t.kind)),
                1 => say!("1 part"),
                _ => say!("{n} parts", n = more),
            };
            Record::from([
                ("id".into(), text(id_of(&t.path))),
                ("name".into(), text(Editor::called(t))),
                ("kind".into(), text(kind)),
                // Not a part, which belongs to something above it.
                ("top".into(), Val::Flag(t.path[0] != "part")),
                ("fine".into(), Val::Flag(theme && !Editor::is_theme(&t.path))),
                ("active".into(), Val::Flag(t.path == self.thing)),
            ])
        };
        if !theme {
            return all.iter().map(row).collect();
        }
        let (whole, single): (Vec<_>, Vec<_>) = all.iter().partition(|(t, _)| Editor::is_theme(&t.path));
        let mut out: Vec<Record> = whole.into_iter().map(row).collect();
        if !single.is_empty() {
            out.push(Record::from([
                ("id".into(), text("fine")),
                ("tune".into(), text(say!("Fine tune"))),
                ("open".into(), Val::Flag(self.fine)),
            ]));
            out.extend(single.into_iter().filter(|_| self.fine).map(row));
        }
        out
    }

    /// The things below the open topic, and for a panel that is closed how many parts it hides.
    fn fitting(&self, skin: &Skin) -> Vec<(&Thing, usize)> {
        let fits = |t: &Thing| t.path == self.thing || self.fitting.contains(&t.path);
        // The panel that a part is listed under: that of the chosen thing, if it is in there, or else the first.
        let chosen = match &self.thing[..] {
            [group, name] if group == "panel" => skin.panel(name),
            [_, name] => skin.panels_with(name).first().copied(),
            _ => None,
        };
        let holder = |t: &Thing| {
            let all = skin.panels_with(&t.name);
            all.iter().find(|p| Some(**p) == chosen).or(all.first()).copied()
        };
        let (parts, tops): (Vec<&Thing>, Vec<&Thing>) = self.things.iter().partition(|t| t.path[0] == "part");
        let parts: Vec<_> = parts.into_iter().filter(|t| fits(t)).map(|t| (t, holder(t))).collect();
        let mut out = vec![];
        for t in tops {
            let panel = skin.panel(&t.name).filter(|_| t.path[0] == "panel");
            let its = parts.iter().filter(|p| panel.is_some() && p.1 == panel);
            if !fits(t) && its.clone().next().is_none() {
                continue;
            }
            let open = panel.is_some() && panel == chosen;
            out.push((t, if open { 0 } else { its.clone().count() }));
            out.extend(its.filter(|_| open).map(|p| (p.0, 0)));
        }
        // Those that no panel uses at the moment.
        out.extend(parts.iter().filter(|p| p.1.is_none()).map(|p| (p.0, 0)));
        out
    }

    /// The settings of the thing that belong to the topic. Those of a state are below a heading that opens and closes.
    fn rows(&self, skin: &Skin) -> Vec<Record> {
        let mut out = vec![];
        let mut group = "";
        let shown = self.topic.of(&self.knobs);
        for k in &shown {
            let state = k.state().map(id_of);
            if k.group != group {
                group = &k.group;
                // The topic is said at the top, and a heading for each of its settings would only be in the way.
                if state.is_some() || self.topic == Topic::All || k.path[0] == "springs" {
                    let its = shown.iter().filter(|o| o.group == k.group).count();
                    let open = state.as_ref().is_some_and(|s| self.states.contains(s));
                    out.push(Record::from([
                        ("id".into(), text(format!("{}|~", id_of(&k.path[..k.path.len() - 1])))),
                        ("heading".into(), text(heading(group, k.path[0] == "springs"))),
                        ("spring".into(), Val::Flag(k.path[0] == "springs")),
                        ("state".into(), text(state.clone().unwrap_or_default())),
                        ("open".into(), Val::Flag(open)),
                        ("number".into(), text(its.to_string())),
                    ]));
                }
            }
            if state.is_some_and(|s| !self.states.contains(&s)) {
                continue;
            }
            let live = k.shown.starts_with('{');
            let (slider, color, word) = match k.means {
                Means::Slider { .. } => (!live, false, false),
                Means::Color => (false, true, false),
                Means::Choice => (false, false, true),
            };
            let whole = k.path[0] == "colors";
            let says = if whole { words::color_says(&k.path[1]) } else { "" };
            let swatch = if color { skin.color(&k.shown).map(color_text) } else { None };
            out.push(Record::from([
                ("id".into(), text(id_of(&k.path))),
                ("label".into(), text(self.label(k))),
                ("shown".into(), text(self.said(k))),
                ("says".into(), text(ours::named(says))),
                ("whole".into(), Val::Flag(whole)),
                ("at".into(), Val::Num(self.at(k) as f64)),
                ("set".into(), Val::Flag(k.written.is_some())),
                ("optional".into(), Val::Flag(k.optional())),
                ("slider".into(), Val::Flag(slider)),
                ("word".into(), Val::Flag(word)),
                ("color".into(), Val::Flag(color)),
                ("swatch".into(), text(swatch.unwrap_or("none".into()))),
                ("open".into(), Val::Flag(self.chosen.as_ref() == Some(&k.path))),
            ]));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "[colors]\nink = '#fff'\n[springs]\ncalm = { speed = 20 }\n[panel.a]\nwidth = 100\ncontent = ['the_b']\n\
                        [part.the_b]\ntext = 'x'\ncolor = 'ink'\nwhen.hover = { scale = 1.1, color = '#f00' }\n";

    fn path(p: &str) -> Vec<String> {
        p.split('/').map(String::from).collect()
    }
    fn list(e: &mut Editor, name: &str, key: &str) -> Vec<String> {
        let skin = reshell_skin::parse(&e.text).unwrap();
        let Val::List(rows) = e.values(&skin).remove(name).unwrap() else { panic!() };
        rows.iter().filter_map(|r| Some(r.get(key)?.show())).collect()
    }

    #[test]
    fn one_topic_is_open_and_has_only_its_things() {
        let mut e = Editor::new(FILE.into(), (1.0, 1.0)).unwrap();
        assert_eq!(list(&mut e, "things", "heading").len(), TOPICS.len());
        // The colours of the whole skin are first and chosen, and the rest is folded away.
        assert_eq!(list(&mut e, "things", "name"), ["Theme colours"]);
        assert_eq!(list(&mut e, "things", "tune"), ["Fine tune"]);
        assert_eq!(e.thing, path("colors"));
        // The panel has no colour of its own, but a part in it has.
        e.fine = true;
        assert_eq!(list(&mut e, "things", "name"), ["Theme colours", "A"]);
        assert_eq!(list(&mut e, "things", "kind"), ["whole skin", "1 part"]);
        // The colours of the skin say nothing about its size, so the first thing that does is shown.
        assert!(e.turn(Topic::Place));
        assert_eq!(e.thing, path("panel/a"));
        assert_eq!(list(&mut e, "things", "name"), ["A", "The b"]);
        e.pick(path("part/the_b"));
        assert!(!e.turn(Topic::Text), "it stays");
        assert_eq!(list(&mut e, "things", "name"), ["A", "The b"]);
        // Whatever was pointed at is in the list, also when it has no such setting yet.
        e.pick(path("panel/a"));
        assert_eq!(list(&mut e, "things", "name"), ["A", "The b"]);
        // A second click closes the topic, and the settings on the right stay.
        e.pick(path("part/the_b"));
        assert!(!e.turn(Topic::Text));
        assert!(list(&mut e, "things", "name").is_empty() && !list(&mut e, "knobs", "label").is_empty());
        assert!(!e.turn(Topic::Text) && !e.folded);
    }

    #[test]
    fn colours_begin_with_the_theme() {
        let mut e = Editor::new(FILE.into(), (1.0, 1.0)).unwrap();
        // What was pointed at can be seen in the list.
        e.pick(path("part/the_b"));
        assert_eq!(list(&mut e, "things", "name"), ["Theme colours", "A", "The b"]);
        assert_eq!(list(&mut e, "things", "fine"), ["no", "yes", "yes"]);
        // Going back to the theme leaves the list as it is, and so does closing the topic for a moment.
        e.pick(path("colors"));
        assert!(e.fine && !e.turn(Topic::Colors) && !e.turn(Topic::Colors) && e.fine);
        // From another topic it begins with the theme again, also when the part has a colour.
        e.pick(path("part/the_b"));
        assert!(!e.turn(Topic::Text), "it stays");
        assert!(list(&mut e, "things", "tune").is_empty(), "only colours have two levels");
        assert!(e.turn(Topic::Colors));
        assert_eq!((&e.thing, e.fine), (&path("colors"), false));
        // Without named colours there is nothing to put first.
        let mut e = Editor::new(
            FILE.replace("[colors]\nink = '#fff'\n", "").replace("'ink'", "'#fff'").into(),
            (1.0, 1.0),
        )
        .unwrap();
        e.turn(Topic::Text);
        e.turn(Topic::Colors);
        assert_eq!(e.thing, path("part/the_b"));
        assert_eq!(list(&mut e, "things", "name"), ["A", "The b"]);
        assert!(list(&mut e, "things", "tune").is_empty());
    }

    #[test]
    fn the_right_has_few_settings_and_closed_states() {
        let mut e = Editor::new(FILE.into(), (1.0, 1.0)).unwrap();
        e.pick(path("part/the_b"));
        e.turn(Topic::Text);
        assert_eq!(
            list(&mut e, "knobs", "label"),
            [
                "Text, symbols",
                "Shadow of the text",
                "Outline of the text",
                "Text size",
                "Text weight",
                "Italic",
                "Space between letters",
                "Text starts"
            ]
        );
        assert_eq!(list(&mut e, "knobs", "heading"), ["When hover"]);
        assert_eq!(list(&mut e, "knobs", "number"), ["1"]);
        let state = list(&mut e, "knobs", "state")[0].clone();
        e.unfold(&state);
        assert_eq!(list(&mut e, "knobs", "label").len(), 9);
        // It stays open in another topic, and is closed again for another thing.
        e.turn(Topic::Place);
        assert_eq!(list(&mut e, "knobs", "label").last().unwrap(), "Scale");
        e.pick(path("panel/a"));
        assert!(e.states.is_empty());
        // Springs have a heading each, with the button that shows them.
        e.turn(Topic::Movement);
        e.pick(path("springs"));
        assert_eq!(list(&mut e, "knobs", "heading"), ["Calm"]);
    }
}
