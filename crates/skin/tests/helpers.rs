//! What a skin may say about a program of the person: its name, and what to take out of its answers. Nothing else, and above
//! all nothing that would be run or told to it.
use reshell_skin::*;

fn problems(src: &str) -> Vec<String> {
    parse(src).err().map_or(vec![], |p| p.0.iter().map(|p| p.to_string()).collect())
}

const SKIN: &str = r#"
[permissions]
helpers = ["GPU"]

[data.card]
from = "helper"
helper = "gpu"
pick = { heat = "temperature" }
rows = "fans"
row = { name = "name", speed = "rpm" }

[panel.p]
place = "top"
content = ["heat", "fans"]
[part.heat]
text = "{data.card.heat:0} °C"
when."data.card.failed" = { opacity = 0.4 }
[part.fans]
type = "list"
of = "data.card"
each = "fan"
[part.fan]
text = "{item.name} {item.speed}"
"#;

#[test]
fn a_skin_names_a_helper_and_what_it_shows_of_it() {
    let s = parse(SKIN).unwrap_or_else(|e| panic!("{e}"));
    let from = &s.feed("card").unwrap().from;
    let Origin::Helper(h) = from else { panic!("{from:?}") };
    assert_eq!((&h.helper[..], &h.taken.pick[0].1), ("gpu", &vec!["temperature".to_string()]));
    assert_eq!(
        (from.values(), from.fields(), from.pictures()),
        (vec!["heat"], vec!["name", "speed"], vec![])
    );
    assert!(from.lists() && from.private(), "nothing of it is shown without a yes");
    assert_eq!(s.asks.helpers, ["gpu"]);
    assert_eq!(s.asks.lines(), ["read what your helper \"gpu\" says"]);
}

#[test]
fn what_is_wrong_is_told_with_its_line() {
    for (from, to, says) in [
        ("[\"GPU\"]", "[]", "add helpers = [\"gpu\"] under [permissions]"),
        ("helper = \"gpu\"\n", "", "needs helper ="),
        ("helper = \"gpu\"", "helper = \"../gpu\"", "cannot be the name of a helper"),
        ("[\"GPU\"]", "[\"C:/gpu\"]", "cannot be the name of a helper"),
        ("helper = \"gpu\"", "helper = \"nul\"", "cannot be the name of a helper"),
        (
            "pick = { heat = \"temperature\" }\nrows = \"fans\"\nrow = { name = \"name\", speed = \"rpm\" }",
            "",
            "needs pick",
        ),
        ("row = { name", "rowe = { name", "rows needs row"),
        ("heat = \"temperature\"", "failed = \"temperature\"", "every source has \"failed\" already"),
        ("rows = \"fans\"\nrow = { name = \"name\", speed = \"rpm\" }", "", "it needs rows and row"),
    ] {
        assert!(SKIN.contains(from), "{from}");
        let said = problems(&SKIN.replace(from, to)).join("\n");
        assert!(said.contains(says), "{says}:\n{said}");
    }
}

/// Neither a value of the skin nor an answer of the person has a way to the program, and no skin says what it is.
#[test]
fn a_skin_can_tell_a_helper_nothing() {
    for more in [
        "run = \"powershell\"",
        "args = [\"{my.x}\"]",
        "address = \"http://localhost\"",
        "every = 5",
        "say = \"{ask.x}\"",
        "pictures = [\"name\"]",
        "link = \"name\"",
    ] {
        let src = SKIN.replace("helper = \"gpu\"", &format!("helper = \"gpu\"\n{more}"));
        let said = problems(&src).join("\n");
        assert!(said.contains("[data.card] has no setting"), "{more}: {said}");
    }
    for name in ["{my.x}", "{ask.x}", "gpu --all", "gpu\" & calc"] {
        let src = SKIN.replace("helper = \"gpu\"", &format!("helper = '{name}'"));
        assert!(!problems(&src).is_empty(), "{name}");
    }
}

/// What stands in the guide and in the examples is what people copy.
#[test]
fn the_examples_work() {
    let guide = include_str!("../../../docs/HELPERS.md");
    // They stand in a list, so each line is set in by three.
    let plain =
        |t: &str| t.lines().map(|l| l.strip_prefix("   ").unwrap_or(l)).collect::<Vec<_>>().join("\n");
    let all: Vec<String> =
        guide.split("```toml").skip(1).filter_map(|t| t.split("```").next()).map(plain).collect();
    let [helper, skin] = &all[..] else { panic!("{}", all.len()) };
    let made = HelperFile::parse(helper).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((&made.name[..], &made.args[..]), ("Graphics card", &["gpu.py".to_string()][..]));
    assert_eq!(parse(skin).unwrap_or_else(|e| panic!("{e}")).asks.helpers, ["gpu"]);

    let helper = include_str!("../../../examples/helpers/temperature/helper.toml");
    let made = HelperFile::parse(helper).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((&made.run[..], made.every), ("powershell", None));
    let skin = include_str!("../../../examples/skins/temperature/skin.toml");
    assert_eq!(parse(skin).unwrap_or_else(|e| panic!("{e}")).asks.helpers, ["temperature"]);
}
