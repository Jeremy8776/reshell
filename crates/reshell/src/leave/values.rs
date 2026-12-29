//! What stands in the window: the questions as rows, and the words around them.
use super::{ALL_COVERS_ONLINE, Row};
use reshell_skin::{Record, Val};

fn text(s: impl Into<String>) -> Val {
    Val::Text(s.into())
}

fn row(r: &Row) -> Record {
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
    (n > 1).then(|| if all { format!("Allow all {n}") } else { format!("Allow all {n} that stay offline") })
}

pub fn values(rows: &[Row]) -> Record {
    let (online, home): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|r| r.online.is_some());
    let list = |all: Vec<&Row>| Val::List(all.into_iter().map(row).collect());
    let title = if rows.len() == 1 { "May this skin do that?" } else { "What may your skins do?" };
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
