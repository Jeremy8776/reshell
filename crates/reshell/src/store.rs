//! The small files that Reshell keeps for itself, such as its settings. They are written in one step, so none is ever
//! half there. One with a mistake in it was changed by hand or by another version: before Reshell writes over it,
//! it is kept beside the new one with `.broken` after its name.
use std::path::Path;

/// Put `text` in the place of this file. `sound` says whether everything in the old one was understood.
pub fn write(folder: &Path, name: &str, text: &str, sound: impl Fn(&str) -> bool) -> Result<(), String> {
    let (file, new) = (folder.join(name), folder.join(name).with_extension("new"));
    let old = std::fs::read(&file).ok();
    let broken = old.is_some_and(|o| !std::str::from_utf8(&o).is_ok_and(sound));
    let keep =
        || if broken { std::fs::copy(&file, folder.join(broken_name(name))).map(|_| ()) } else { Ok(()) };
    std::fs::create_dir_all(folder)
        .and_then(|_| keep())
        .and_then(|_| std::fs::write(&new, text))
        .and_then(|_| std::fs::rename(&new, &file))
        .map_err(|e| format!("{} cannot be written: {e}", file.display()))
}

pub fn broken_name(name: &str) -> String {
    format!("{name}.broken")
}

/// The line on which something in the file begins.
pub fn line(text: &str, at: usize) -> usize {
    text.bytes().take(at).filter(|b| *b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_is_kept_and_a_sound_one_is_not() {
        let folder = std::env::temp_dir().join(format!("reshell-store-{}", std::process::id()));
        let read = |n: &str| std::fs::read(folder.join(n)).ok();
        let sound = |t: &str| t.starts_with("good");
        write(&folder, "a.toml", "good 1", sound).unwrap();
        write(&folder, "a.toml", "good 2", sound).unwrap();
        assert_eq!((read("a.toml"), read("a.toml.broken")), (Some(b"good 2".to_vec()), None));
        for bad in [&b"mine"[..], b"good \xff"] {
            std::fs::write(folder.join("a.toml"), bad).unwrap();
            write(&folder, "a.toml", "good 3", sound).unwrap();
            assert_eq!(
                (read("a.toml"), read("a.toml.broken")),
                (Some(b"good 3".to_vec()), Some(bad.to_vec()))
            );
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn lines_are_counted_from_one() {
        assert_eq!([0, 1, 2, 9].map(|at| line("a\nb", at)), [1, 1, 2, 2]);
    }
}
