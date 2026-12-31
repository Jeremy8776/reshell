//! What stands in the window: the questions as rows, and the words around them.
use super::{ALL_COVERS_ONLINE, Row};
use crate::permit::Wish;
use reshell_skin::{Record, Val};

fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}

fn row(r: &Row) -> Record {
    // A program is no wish of the skin, and the answer counts for all skins.
    if let Wish::Helper(p) = &r.wish {
        let (name, run) = (crate::permit::name(&p.name), p.command());
        return Record::from([
            ("id".into(), text(r.id.to_string())),
            ("title".into(), text(format!("Run your helper \"{name}\"?"))),
            ("what".into(), text(&run)),
            ("note".into(), text(r.wish.note())),
            ("reach".into(), text("")),
            (
                "folder".into(),
                text(format!("\"{}\" reads it. It is in {}", r.name, p.program.folder.display())),
            ),
            ("yes".into(), text(format!("Allow the helper \"{name}\" to run {run}"))),
            ("no".into(), text(format!("Do not allow the helper \"{name}\" to run {run}"))),
        ]);
    }
    let lines = r.wish.lines();
    let what = match &lines[..] {
        [one] => one.clone(),
        all => all.iter().map(|l| format!("•  {l}")).collect::<Vec<_>>().join("\n"),
    };
    Record::from([
        ("id".into(), text(r.id.to_string())),
        ("title".into(), text(format!("\"{}\" wants to", r.name))),
        ("what".into(), text(what)),
        ("note".into(), text(r.wish.note())),
        ("reach".into(), text(r.online.clone().unwrap_or_default())),
        ("folder".into(), text(&r.folder)),
        // A screen reader says it with the button, which stands far from the text.
        ("yes".into(), text(format!("Allow \"{}\" to {}", r.name, lines.join(", and to ")))),
        ("no".into(), text(format!("Do not allow \"{}\" to {}", r.name, lines.join(", and to ")))),
    ])
}

/// What "Allow all" says, when there is enough for it.
fn all(rows: &[Row]) -> Option<String> {
    let n = rows.iter().filter(|r| r.covered()).count();
    let all = n == rows.len();
    // A program can go online by itself, so then nobody can say that these are all that stay offline.
    let programs = rows.iter().any(Row::is_program);
    (n > 1).then(|| match (all, programs) {
        (true, _) => format!("Allow all {n}"),
        (_, true) => format!("Allow the other {n}"),
        _ => format!("Allow all {n} that stay offline"),
    })
}

pub fn values(rows: &[Row]) -> Record {
    let (online, home): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|r| r.online.is_some());
    let list = |all: Vec<&Row>| Val::List(all.into_iter().map(row).collect());
    let title = if rows.len() == 1 && rows[0].is_program() {
        "May this program run?"
    } else if rows.len() == 1 {
        "May this skin do that?"
    } else {
        "What may your skins do?"
    };
    let apart = !ALL_COVERS_ONLINE && !online.is_empty() && !home.is_empty();
    let button = all(rows);
    Record::from([
        ("title".into(), text(title)),
        ("has_home".into(), Val::Flag(!home.is_empty())),
        ("has_online".into(), Val::Flag(!online.is_empty())),
        ("home".into(), list(home)),
        ("online".into(), list(online)),
        ("several".into(), Val::Flag(rows.len() > 1)),
        ("has_all".into(), Val::Flag(button.is_some())),
        ("all".into(), text(button.unwrap_or_default())),
        (
            "online_about".into(),
            text(match apart {
                true => "These can reach the internet, so each is answered on its own.",
                false => "It can reach the internet. You allow only the addresses that are named here.",
            }),
        ),
    ])
}
