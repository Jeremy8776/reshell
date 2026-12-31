//! The questions that the skin editor asks one after the other: colours, text, shape, size and place, movement. Each is a
//! few of the settings of `knobs`, so that nobody has to read all of them. A setting can belong to two topics: the
//! colour of a text is a colour, and it is about the text.
use crate::knobs::Knob;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Topic {
    #[default]
    Colors,
    Text,
    Shape,
    Place,
    Movement,
    /// Everything there is, for whoever knows what they look for.
    All,
}

/// In the order in which they are shown.
pub const TOPICS: [Topic; 6] =
    [Topic::Colors, Topic::Text, Topic::Shape, Topic::Place, Topic::Movement, Topic::All];

impl Topic {
    pub fn name(self) -> &'static str {
        match self {
            Topic::Colors => "Colours",
            Topic::Text => "Text",
            Topic::Shape => "Shape",
            Topic::Place => "Size and place",
            Topic::Movement => "Movement",
            Topic::All => "Everything",
        }
    }
    /// What it is about, in a few words.
    pub fn says(self) -> &'static str {
        match self {
            Topic::Colors => "Background, text and outlines",
            Topic::Text => "How large, how bold, and its shadow",
            Topic::Shape => "Corners, outlines, shadow",
            Topic::Place => "How large, and where",
            Topic::Movement => "Springs and delays",
            Topic::All => "Every setting there is",
        }
    }
    pub fn by_name(name: &str) -> Option<Topic> {
        TOPICS.into_iter().find(|t| t.name() == name)
    }

    /// Those of the settings of one thing that belong to it.
    pub fn of(self, all: &[Knob]) -> Vec<&Knob> {
        // The colour of a symbol says nothing about text.
        let writes = all.iter().any(|k| k.key() == "text_size");
        all.iter().filter(|k| self.has(k, writes)).collect()
    }

    fn has(self, k: &Knob, writes: bool) -> bool {
        match k.path[0].as_str() {
            "colors" => return matches!(self, Topic::Colors | Topic::All),
            "springs" => return matches!(self, Topic::Movement | Topic::All),
            _ => {}
        }
        let key = k.key();
        match self {
            Topic::All => true,
            Topic::Colors => matches!(
                key,
                "background"
                    | "text_color"
                    | "color"
                    | "fill"
                    | "border"
                    | "bar"
                    | "opacity"
                    | "shadow"
                    | "text_shadow"
                    | "text_outline"
            ),
            Topic::Text => match key {
                "text_size" | "text_weight" | "text_align" | "italic" | "letter_spacing" => true,
                "text_shadow" | "text_outline" | "text_outline_width" => true,
                "color" | "text_color" => writes,
                _ => false,
            },
            Topic::Shape => {
                matches!(key, "radius" | "border" | "border_width" | "shadow" | "thickness" | "line" | "knob")
            }
            Topic::Place => matches!(
                key,
                "size"
                    | "width"
                    | "height"
                    | "most_height"
                    | "padding"
                    | "gap"
                    | "scale"
                    | "place"
                    | "align"
                    | "x"
                    | "y"
                    | "margin"
                    | "rotate"
            ),
            Topic::Movement => matches!(key, "move" | "delay" | "stagger" | "near" | "throw"),
        }
    }
}

impl Knob {
    /// The path of the state that it belongs to, such as `part`, `app`, `when`, `hover`. `None`: it counts always.
    pub fn state(&self) -> Option<&[String]> {
        self.path.get(..4).filter(|p| matches!(p[2].as_str(), "when" | "glide") && self.path.len() > 4)
    }
    /// What it is called in the file. Of a part of a setting, such as one side of `padding`, that setting.
    fn key(&self) -> &str {
        self.path.get(if self.state().is_some() { 4 } else { 2 }).map_or("", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::{knobs, things, things_with};

    const STARTER: &str = include_str!("../../../skins/starter/skin.toml");
    const FILE: &str = "[colors]\nink = '#fff'\n[springs]\ncalm = { speed = 20 }\n[panel.a]\nwidth = 100\ncontent = ['b', 'c']\n\
                        [part.b]\ntext = 'x'\ncolor = 'ink'\nwhen.hover = { scale = 1.1, padding = [1, 2] }\n\
                        [part.c]\ntype = 'icon'\nsymbol = 'E700'\ncolor = 'ink'\nmove = 'calm'\n";

    fn names(topic: Topic) -> Vec<String> {
        things_with(FILE, topic).into_iter().map(|t| t.name).collect()
    }

    #[test]
    fn each_topic_has_the_things_that_say_something_about_it() {
        assert_eq!(names(Topic::Colors), ["Theme colours", "b", "c"]);
        assert_eq!(names(Topic::Text), ["b"], "the colour of a symbol is no text");
        assert!(names(Topic::Shape).is_empty());
        // Also when only a state says it.
        assert_eq!(names(Topic::Place), ["a", "b"]);
        assert_eq!(names(Topic::Movement), ["Springs", "c"]);
        assert_eq!(names(Topic::All), ["Theme colours", "Springs", "a", "b", "c"]);
    }

    #[test]
    fn states_are_told_apart() {
        let all = knobs(FILE, &["part".into(), "b".into()]);
        let place = Topic::Place.of(&all);
        let states: Vec<_> =
            place.iter().filter_map(|k| Some((k.state()?.join("/"), k.key().to_string()))).collect();
        let hover = |key: &str| ("part/b/when/hover".to_string(), key.to_string());
        assert_eq!(states, [hover("padding"), hover("padding"), hover("scale")]);
    }

    /// No setting is only in "Everything", and no topic is as long as that.
    #[test]
    fn every_setting_has_a_topic() {
        for t in things(STARTER) {
            let all = knobs(STARTER, &t.path);
            for k in &all {
                let some = TOPICS[..5].iter().any(|t| t.of(std::slice::from_ref(k)).len() == 1);
                assert!(some || matches!(k.key(), "text_color" | "color"), "{k:?}");
            }
            assert!(TOPICS[..5].iter().all(|t| t.of(&all).len() < all.len().max(20)), "{t:?}");
        }
    }

    #[test]
    fn they_are_found_by_their_names() {
        assert!(TOPICS.iter().all(|t| Topic::by_name(t.name()) == Some(*t) && !t.says().is_empty()));
        assert_eq!(Topic::by_name("Sound"), None);
    }
}
