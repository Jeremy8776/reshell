//! Full paths of files in the folders that a skin may see.
use crate::listing::{GONE, for_shell, plain, reach, server};
use crate::{binned, drives};
use std::collections::HashMap;
use std::path::PathBuf;

/// The full path of something in a folder, for opening it. An error when the folder is no longer inside the allowed one.
pub fn path_of(root: &str, inside: &[String], file: &str) -> Result<PathBuf, String> {
    Paths::default().of(root, inside, file)
}

/// The paths of many files at once. Each folder is looked at only the first time, so this is for one round of asking and not to be
/// kept: a moment later another folder can be in its place.
#[derive(Default)]
pub struct Paths {
    folders: HashMap<(String, Vec<String>), Result<PathBuf, String>>,
}

impl Paths {
    /// As [`path_of`].
    pub fn of(&mut self, root: &str, inside: &[String], file: &str) -> Result<PathBuf, String> {
        if drives::is_bin(root, inside) {
            return binned::path(file);
        }
        if root == drives::COMPUTER && inside.is_empty() {
            return drives::path(file).ok_or_else(|| GONE.into());
        }
        if !plain(file) {
            return Err("Windows cannot open a file with this name".into());
        }
        // Another computer is no folder that could be opened, but what it shares is.
        if let Some(server) = server(root, inside) {
            return Ok(format!(r"{server}\{file}").into());
        }
        let look = || reach(root, inside, false).map(|f| f.1);
        let folder = self.folders.entry((root.into(), inside.to_vec())).or_insert_with(look);
        Ok(for_shell(folder.clone()?.join(file)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_another_computer_shares_has_a_path() {
        let nas = [r"\\nas".to_string()];
        assert_eq!(path_of("Computer", &nas, "music"), Ok(r"\\nas\music".into()));
        for bad in ["", "..", r"a\b", "a "] {
            assert!(path_of("Computer", &nas, bad).is_err(), "{bad}");
        }
        assert!(
            path_of(r"C:\", &nas, "music").is_err() && path_of("Computer", &[r"\\.".into()], "a").is_err()
        );
    }

    #[test]
    fn many_files_of_a_folder_have_the_paths_they_have_alone() {
        let root = std::env::temp_dir().to_string_lossy().trim_end_matches('\\').to_string();
        let mut all = Paths::default();
        for (inside, file) in
            [(vec![], "a.txt"), (vec![], "b.txt"), (vec!["not there".to_string()], "a.txt"), (vec![], "..")]
        {
            for _ in 0..2 {
                assert_eq!(all.of(&root, &inside, file), path_of(&root, &inside, file), "{inside:?} {file}");
            }
        }
        assert_eq!(all.folders.len(), 2);
        assert!(
            all.of(&root, &[], "a.txt").is_ok() && all.of(&root, &["not there".into()], "a.txt").is_err()
        );
    }
}
