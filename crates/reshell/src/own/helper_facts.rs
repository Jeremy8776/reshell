//! What the page of a skin says about the helpers that it reads: what is run, what the person has said to that, and how it is
//! going, with what the program wrote as errors.
use super::facts::text;
use crate::helpers::{Known, folder};
use crate::words::{self, say};
use reshell_skin::{Record, Val};
use reshell_sources::Doing;

/// Before the name of a helper and its mark in the number of its row. No folder of a skin begins with it.
const HELPER: &str = "helper:";

/// The name and the mark of the helper that this row is about.
pub fn row_of(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(HELPER)?.split_once(':')
}

pub fn row(id: &str, k: &Known) -> Record {
    let mark = k.plan.as_ref().map_or("", |p| &p.mark);
    let what = match &k.plan {
        Some(p) => say!(
            "read your helper \"{name}\", for which this runs: {command}. It can do everything that you can do on this computer",
            name = p.name,
            command = p.command()
        ),
        None => say!(
            "read your helper \"{name}\", which has its place in {folder}",
            name = id,
            folder = folder(id).display()
        ),
    };
    Record::from([
        ("id".into(), text(format!("{HELPER}{id}:{mark}"))),
        ("text".into(), text(what)),
        ("answer".into(), text(answer(k))),
        ("allowed".into(), Val::Flag(k.plan.is_some() && k.allowed == Some(true))),
        ("refused".into(), Val::Flag(k.plan.is_some() && k.allowed == Some(false))),
    ])
}

fn answer(k: &Known) -> String {
    let mut out = match (&k.plan, k.allowed) {
        (None, _) => say!("It is not there. Press Allow to look again."),
        (_, None) => super::facts::later(),
        (_, Some(false)) => say!("It is not run, and the skin gets nothing."),
        (_, Some(true)) => match k.state.doing {
            Doing::Runs => say!("It runs now."),
            Doing::Rests => say!("It runs while a panel shows it."),
            Doing::Stopped => say!("It is not started any more. Press Allow to try again."),
        },
    };
    let trouble = k.state.trouble.as_ref().filter(|_| k.allowed == Some(true));
    // The words of the program itself stand last, so that nothing after them can be taken for theirs.
    let wrong = k.wrong.as_ref().map(|w| format!("{}.", words::of(w)));
    for more in [wrong, trouble.map(|t| say!("Last time {what}.", what = words::of(t)))] {
        out += &more.map(|m| format!(" {m}")).unwrap_or_default();
    }
    if k.allowed == Some(true) && !k.state.errors.is_empty() {
        out += &format!("\n{}\n{}", say!("It wrote these errors:"), k.state.errors);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helpers::tests::plan;
    use reshell_sources::HelperState;

    #[test]
    fn a_row_says_what_is_run_and_how_it_goes() {
        let p = plan("gpu", "'gpu.py'");
        let mut k = Known::default();
        k.plan = Some(p.clone());
        let r = row("gpu", &k);
        assert_eq!(row_of(&r["id"].show()), Some(("gpu", &p.mark[..])));
        assert!(
            r["text"].show().contains("everything that you can do") && r["text"].show().contains("gpu.py")
        );
        assert_eq!((r["allowed"].clone(), r["refused"].clone()), (Val::Flag(false), Val::Flag(false)));
        k.allowed = Some(true);
        k.state = HelperState {
            doing: Doing::Stopped,
            trouble: Some("it ended".into()),
            errors: "no sensor".into(),
        };
        let a = row("gpu", &k)["answer"].show();
        assert!(a.contains("try again. Last time it ended.\n") && a.ends_with("no sensor"), "{a}");
        k.allowed = Some(false);
        assert_eq!(row("gpu", &k)["answer"].show(), "It is not run, and the skin gets nothing.");
        let mut none = Known::default();
        none.wrong = Some("there is no such file".into());
        let r = row("gpu", &none);
        assert!(r["text"].show().contains(r"helpers\gpu") && r["answer"].show().contains("no such file."));
        assert_eq!(row_of("Desktop"), None);
    }
}
