//! Which news of a base the person has put off with "Not now": a skin and the state its base had then. When the base changes again,
//! that is news again. Kept in Reshell's own folder, because it is a wish of this person and nothing of the skin.
use crate::settings::quoted;
use crate::store;
use crate::watch::plain;
use std::collections::BTreeMap;
use std::path::Path;
use toml::de::DeTable;

const NAME: &str = "bases.toml";

/// Whether this state of its base was put off.
pub fn is_put_off(own: &Path, skin: &Path, mark: u64) -> bool {
    read(own).get(&plain(skin)) == Some(&mark)
}

pub fn put_off(own: &Path, skin: &Path, mark: u64) -> Result<(), String> {
    let mut all = read(own);
    // Skins that are gone will never ask again.
    all.retain(|f, _| Path::new(f).is_file());
    all.insert(plain(skin), mark);
    let mut out = String::from(
        "# News of the bases of skins that were put off with \"Not now\". Reshell writes this file.\n",
    );
    all.iter().for_each(|(f, m)| out += &format!("{} = \"{m:016x}\"\n", quoted(f)));
    store::write(own, NAME, &out, |old| parse(old).is_some())
}

fn read(own: &Path) -> BTreeMap<String, u64> {
    // Whatever makes no sense in it is asked once more.
    let text = std::fs::read(own.join(NAME)).unwrap_or_default();
    parse(&String::from_utf8_lossy(&text)).unwrap_or_default()
}

fn parse(text: &str) -> Option<BTreeMap<String, u64>> {
    let all = DeTable::parse(text).ok()?;
    let one = |(f, m): (&toml::Spanned<_>, &toml::Spanned<toml::de::DeValue>)| {
        let f: &std::borrow::Cow<str> = f.get_ref();
        Some((f.to_string(), u64::from_str_radix(m.get_ref().as_str()?, 16).ok()?))
    };
    all.get_ref().iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_now_counts_until_the_base_changes_again() {
        let own = std::env::temp_dir().join(format!("reshell-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(own.join("it's")).unwrap();
        let (a, b) = (own.join("it's/skin.toml"), own.join("other.toml"));
        std::fs::write(&a, "").unwrap();
        assert!(!is_put_off(&own, &a, 7));
        put_off(&own, &a, 7).unwrap();
        put_off(&own, &b, 8).unwrap();
        assert!(is_put_off(&own, &a, 7) && !is_put_off(&own, &a, 8) && is_put_off(&own, &b, 8));
        std::fs::write(own.join(NAME), "nonsense").unwrap();
        assert!(!is_put_off(&own, &a, 7));
        std::fs::remove_dir_all(own).unwrap();
    }
}
