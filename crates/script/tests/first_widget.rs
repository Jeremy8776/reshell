//! The guide for a first widget: what it tells people to write works, and is what the finished widget has.
mod common;
use common::*;
use reshell_skin::*;

const GUIDE: &str = include_str!("../../../docs/FIRST-WIDGET.md");
const DONE: &str = include_str!("../../../docs/art/widget/skin.toml");
const SCRIPT: &str = include_str!("../../../docs/art/widget/water.luau");

fn blocks(kind: &str) -> Vec<String> {
    let guide = GUIDE.replace("\r\n", "\n");
    let fence = format!("```{kind}\n");
    guide.split(&fence).skip(1).map(|t| t.split("```").next().unwrap().to_string()).collect()
}

#[test]
fn each_step_of_the_guide_works() {
    let done = DONE.replace("\r\n", "\n");
    parse(&done).unwrap_or_else(|e| panic!("{e}"));
    let (whole, pieces): (Vec<_>, Vec<_>) =
        blocks("toml").into_iter().partition(|t| t.starts_with("format = 2"));
    assert_eq!((whole.len(), pieces.len()), (2, 3));
    for t in &whole {
        parse(t).unwrap_or_else(|e| panic!("{e}\n{t}"));
    }
    for t in &pieces {
        assert!(done.contains(t.trim_end()), "not in the finished widget:\n{t}");
    }
    // The mistake to make on purpose, and what Reshell says to it.
    let wrong = parse(&whole[1].replace("radius", "raduis")).unwrap_err();
    assert!(GUIDE.contains(&wrong.0[0].message), "{wrong}");
}

#[test]
fn its_button_counts() {
    assert_eq!(blocks("lua"), [SCRIPT.replace("\r\n", "\n")]);
    let mut d = Desk::empty();
    d.my.insert("glasses".into(), Val::Num(0.0));
    d.start(SCRIPT).unwrap_or_else(|p| panic!("{p}"));
    d.call("drink").unwrap();
    d.call("drink").unwrap();
    assert_eq!(d.num("glasses"), 2.0);
    d.call("again").unwrap();
    assert_eq!(d.num("glasses"), 0.0);
}
