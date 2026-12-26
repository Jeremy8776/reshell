//! Shows a movement in the editor. A spring can only be seen when something moves, so everything that uses it
//! is put a little higher for a moment. That is a text like any other, which is shown but never saved.
use crate::write::{find, quoted, set};
use toml::de::{DeTable, DeValue};

/// How much higher.
const HOP: f32 = 16.0;

/// The skin with everything lifted that moves by the setting at this path: a spring, or the `move` of
/// something. `None`: nothing does.
pub fn swing(src: &str, path: &[String]) -> Option<String> {
    let doc = DeTable::parse(src).ok()?;
    let doc = doc.get_ref();
    let mut out = None;
    for (thing, spring) in lifted(src, doc, path) {
        let of = |key: &str| [&thing[..], &[key.to_string()]].concat();
        let y = match find(doc, &of("y")).map(|v| v.get_ref()) {
            None => 0.0,
            Some(DeValue::Integer(i)) => i.as_str().parse().unwrap_or(0.0),
            Some(DeValue::Float(f)) => f.as_str().parse().unwrap_or(0.0),
            // It follows a value.
            Some(_) => continue,
        };
        let now = out.as_deref().unwrap_or(src);
        let new = set(now, &of("move"), &spring);
        let new = new.and_then(|t| set(&t, &of("y"), &crate::knobs::number(y - HOP)));
        out = new.ok().or(out);
    }
    out
}

/// The panels and parts that move by the setting at this path, as paths.
pub fn movers(src: &str, path: &[String]) -> Vec<Vec<String>> {
    let Ok(doc) = DeTable::parse(src) else { return vec![] };
    lifted(src, doc.get_ref(), path).into_iter().map(|l| l.0).collect()
}

/// The same with the `move` that each of them gets.
fn lifted(src: &str, doc: &DeTable, path: &[String]) -> Vec<(Vec<String>, String)> {
    let mut out = vec![];
    if path[0] == "springs" {
        let Some(name) = path.get(1) else { return out };
        for group in ["panel", "part"] {
            let Some(DeValue::Table(all)) = doc.get(group).map(|g| g.get_ref()) else { continue };
            for (k, _) in all.iter().filter(|(_, v)| uses(v.get_ref(), name)) {
                out.push((vec![group.into(), k.get_ref().to_string()], quoted(name, None)));
            }
        }
    } else if let Some(at) = path.iter().position(|p| p == "move").filter(|at| *at > 1)
        && let Some(v) = find(doc, &path[..=at])
    {
        out.push((path[..2].to_vec(), src[v.span()].into()));
    }
    out
}

/// Whether something in here moves by this spring, in any of its states.
fn uses(v: &DeValue, spring: &str) -> bool {
    let DeValue::Table(t) = v else { return false };
    t.iter().any(|(k, v)| match v.get_ref() {
        DeValue::String(s) => k.get_ref() == "move" && s == spring,
        inner => uses(inner, spring),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(p: &str) -> Vec<String> {
        p.split('/').map(String::from).collect()
    }

    #[test]
    fn everything_with_the_spring_hops() {
        let src = "[springs]\na = { speed = 9 }\nb = { speed = 9 }\n[panel.p]\ncontent = ['x', 'z']\nmove = 'a'\n\
                   [part.x]\ntext = 'x'\ny = 4\nwhen.hover = { move = 'a' }\n[part.z]\ntext = 'z'\nmove = { speed = 3 }\n";
        let out = swing(src, &path("springs/a/speed")).unwrap();
        let skin = crate::parse(&out).unwrap();
        let y = |p: &crate::Props| p.y.clone();
        assert_eq!(y(&skin.panels[0].base), Some(crate::Num::Is(-16.0)));
        assert_eq!(y(&skin.parts[0].base), Some(crate::Num::Is(-12.0)));
        assert_eq!(skin.parts[0].base.movement, skin.panels[0].base.movement);
        assert_eq!(y(&skin.parts[1].base), None);
        assert_eq!(swing(src, &path("springs/b/speed")), None);
        assert_eq!(movers(src, &path("springs/a/speed")), [path("panel/p"), path("part/x")]);
        // The spring of one thing only.
        let skin = crate::parse(&swing(src, &path("part/z/move/speed")).unwrap()).unwrap();
        assert_eq!((y(&skin.panels[0].base), y(&skin.parts[1].base)), (None, Some(crate::Num::Is(-16.0))));
        assert_eq!(swing(src, &path("part/x/y")), None);
    }
}
