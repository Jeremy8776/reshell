//! Answers for the sources of a skin in a picture. They are the same for every skin and every computer, so what a
//! person listens to never gets into one.
use reshell_skin::{Answer, Fed, Origin, Record, Skin, Val};
use std::rc::Rc;

/// The numbers of the covers. A picture shows the first letter of the song in their place.
pub const COVERS: u64 = 300;
/// Of which player, which song, by whom, and where it stands.
pub const SONGS: [(&str, &str, &str, &str); 2] = [
    ("Music", "Morning by the Lake", "The Paper Boats", "Small Maps"),
    ("Browser", "How to Fold a Map", "Travel Channel", ""),
];

fn song(i: usize) -> Record {
    let (app, title, artist, album) = SONGS[i];
    let text = |t: &str| if t.is_empty() { Val::Nothing } else { Val::Text(t.into()) };
    Record::from([
        ("id".into(), text(app)),
        ("app".into(), text(app)),
        ("title".into(), text(title)),
        ("artist".into(), text(artist)),
        ("album".into(), text(album)),
        ("playing".into(), Val::Flag(i == 0)),
        ("position".into(), Val::Num(84.0)),
        ("length".into(), Val::Num(215.0)),
        ("cover".into(), Val::Picture(COVERS + i as u64, 0)),
    ])
}

fn answer(from: &Origin) -> Answer {
    let (mut values, mut list) = (Record::new(), vec![]);
    match from {
        Origin::Media => {
            values = song(0);
            values.remove("id");
            list = (0..SONGS.len()).map(song).collect();
        }
        Origin::Counter { path, .. } => {
            // Whether it is a share or an amount only shows in its name.
            let by = if path.to_lowercase().contains("bytes") { 100_000.0 } else { 1.0 };
            if from.lists() {
                let one = |(name, n): (&str, f64)| {
                    let name = Val::Text(name.into());
                    let value = Val::Num(n * by);
                    Record::from([
                        ("id".into(), name.clone()),
                        ("name".into(), name),
                        ("value".into(), value),
                    ])
                };
                list = [("First", 42.0), ("Second", 17.0), ("Third", 8.0), ("Fourth", 3.0)].map(one).into();
            } else {
                values.insert("value".into(), Val::Num(37.0 * by));
            }
        }
    }
    Answer { values, list, known: true, ..Default::default() }
}

pub fn answers(skin: &Skin) -> Fed {
    skin.feeds.iter().map(|f| (f.name.clone(), Rc::new(answer(&f.from)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_have_all_that_the_format_promises() {
        let counter = r"counter='\Disk(*)\Bytes'";
        let src = format!(
            "[data.a]\nfrom='media'\n[data.b]\nfrom='counter'\n{counter}\n[data.c]\nfrom='counter'\n{counter}\njoin='sum'"
        );
        let skin = reshell_skin::parse(&src).unwrap();
        let made = answers(&skin);
        for f in &skin.feeds {
            let a = &made[&f.name];
            assert!(f.from.values().iter().all(|v| a.values.contains_key(*v)), "{}", f.name);
            assert_eq!(f.from.lists(), !a.list.is_empty());
            assert!(a.list.iter().all(|e| f.from.fields().iter().all(|v| e.contains_key(*v))));
        }
        assert_eq!(made["c"].values["value"], Val::Num(3_700_000.0));
    }
}
