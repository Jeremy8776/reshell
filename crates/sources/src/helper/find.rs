//! Which program `run` in a `helper.toml` means.
//!
//! Invariants:
//! - The answer is one full path on a disk of this computer, and that very file is started. Windows never gets to look for
//!   it, because it would look in the current folder as well.
//! - A name alone means a program in one of the folders in `PATH`. A file with that name beside `helper.toml` is only
//!   meant by `./name.exe`.
//! - Only an `.exe`. Windows would start a `.bat` or `.cmd` through its command line, which reads its arguments anew.
use crate::far::is_far_disk;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};

/// Endings that people try to run and that are no programs, and what runs them.
const OTHERS: [(&str, &str); 8] = [
    ("ps1", "powershell"),
    ("py", "python"),
    ("pyw", "python"),
    ("js", "node"),
    ("rb", "ruby"),
    ("vbs", "cscript"),
    ("bat", "cmd"),
    ("cmd", "cmd"),
];
/// The file has a meaning only for a part of Windows.
const SPECIAL: u32 = 0x400;

/// `folder`: where the `helper.toml` is.
pub fn program(run: &str, folder: &Path) -> Result<PathBuf, String> {
    find(run, folder, &std::env::var_os("PATH").unwrap_or_default())
}

fn find(run: &str, folder: &Path, path: &std::ffi::OsStr) -> Result<PathBuf, String> {
    let odd = |c: char| c.is_control() || "\"*?<>|".contains(c);
    if run.trim() != run || run.is_empty() || run.contains(odd) {
        return Err(format!("run = \"{run}\" cannot be a program"));
    }
    let ending = Path::new(run).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if let Some((_, with)) = OTHERS.iter().find(|o| o.0 == ending) {
        let how = "and give it the file in args";
        return Err(format!("only an .exe can be run, not \"{run}\". Run {with} instead {how}"));
    }
    if !run.contains(['/', '\\', ':']) {
        let file = if ending == "exe" { run.to_string() } else { format!("{run}.exe") };
        let places = std::env::split_paths(path).filter(|p| local(p) && !same(p, folder));
        return places.map(|p| p.join(&file)).find(|p| is_program(p)).ok_or_else(|| {
            format!(
                "there is no {file} in the folders where Windows looks for programs. Write its whole path"
            )
        });
    }
    let file = match run.strip_prefix("./").or(run.strip_prefix(r".\")) {
        Some(rest) => {
            let rest = Path::new(rest);
            // Not further up, and not to another disk.
            if !rest.components().all(|c| matches!(c, Component::Normal(_))) || run[2..].contains(':') {
                return Err(format!("\"{run}\" leads out of the folder of the helper"));
            }
            folder.join(rest)
        }
        None => PathBuf::from(run),
    };
    if !local(&file) {
        return Err(format!(
            "run = \"{run}\" needs a name alone, such as \"python\", a file beside helper.toml, such as \"./mine.exe\", \
             or a whole path on this computer"
        ));
    }
    if ending != "exe" {
        return Err(format!("only an .exe can be run, not \"{run}\""));
    }
    is_program(&file).then(|| file.clone()).ok_or_else(|| format!("there is no program {}", file.display()))
}

/// A full path on a disk of this computer, without a way back in it.
fn local(p: &Path) -> bool {
    let mut parts = p.components();
    let Some(Component::Prefix(disk)) = parts.next() else { return false };
    let Prefix::Disk(letter) = disk.kind() else { return false };
    parts.next() == Some(Component::RootDir)
        && parts.all(|c| matches!(c, Component::Normal(_)))
        && !is_far_disk(&format!("{}:", letter as char))
}

fn same(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    real(a).is_some_and(|a| Some(a) == real(b))
}

/// Not the empty files that stand for programs of the Store: the one called `python.exe` may only open the Store.
fn is_program(p: &Path) -> bool {
    let empty = |m: &std::fs::Metadata| m.len() == 0 && m.file_attributes() & SPECIAL != 0;
    let link = std::fs::symlink_metadata(p);
    link.is_ok_and(|m| m.is_symlink() || !empty(&m)) && std::fs::metadata(p).is_ok_and(|m| m.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::fs;

    struct Place(PathBuf);
    impl Place {
        fn new(name: &str) -> Place {
            let p = std::env::temp_dir().join(format!("reshell-find-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            ["own", "one", "two"].iter().for_each(|f| fs::create_dir_all(p.join(f)).unwrap());
            Place(p)
        }
        fn at(&self, file: &str) -> PathBuf {
            let p = self.0.join(file);
            fs::write(&p, "MZ").unwrap();
            p
        }
        fn path(&self) -> OsString {
            // One that is no whole path, one of another computer, the folder of the helper itself, and two good ones.
            let all = [".".into(), PathBuf::new(), r"\\server\share".into(), self.0.join("own")];
            std::env::join_paths(all.into_iter().chain([self.0.join("one"), self.0.join("two")])).unwrap()
        }
        fn find(&self, run: &str) -> Result<PathBuf, String> {
            find(run, &self.0.join("own"), &self.path())
        }
    }
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_name_alone_is_looked_for_in_path_and_never_beside_the_helper() {
        let p = Place::new("path");
        p.at("own/tool.exe");
        assert!(p.find("tool").is_err_and(|e| e.contains("there is no tool.exe")));
        let second = p.at("two/tool.exe");
        assert_eq!(p.find("tool"), Ok(second.clone()));
        assert_eq!(p.find("tool.EXE").map(|f| f.exists()), Ok(true));
        let first = p.at("one/tool.exe");
        assert_eq!(p.find("tool"), Ok(first));
        // The tests of a package run in its folder, and this file is in it.
        assert!(Path::new("Cargo.toml").exists() && p.find("Cargo.toml").is_err());
        assert_eq!(p.find("python3.11"), Err("there is no python3.11.exe in the folders where Windows looks for programs. Write its whole path".into()));
    }

    #[test]
    fn a_file_of_ones_own_is_named_with_a_point_and_cannot_lead_out() {
        let p = Place::new("own");
        let mine = p.at("own/mine.exe");
        p.at("one/tool.exe");
        assert_eq!(p.find("./mine.exe").map(|f| f.canonicalize().unwrap()), Ok(mine.canonicalize().unwrap()));
        assert!(p.find(r".\mine.exe").is_ok());
        for out in
            [r"./../one/tool.exe", r".\..\one\tool.exe", r"./C:\Windows\notepad.exe", r".//server/a.exe"]
        {
            assert!(p.find(out).is_err(), "{out}");
        }
        for odd in [
            r"sub\mine.exe",
            "../one/tool.exe",
            "C:tool.exe",
            r"\\server\share\a.exe",
            r"\\?\C:\a.exe",
            r"\a.exe",
        ] {
            assert!(p.find(odd).is_err_and(|e| e.contains("whole path") || e.contains("cannot be")), "{odd}");
        }
    }

    #[test]
    fn only_an_exe_is_run() {
        let p = Place::new("exe");
        let whole = p.at("two/tool.exe");
        assert_eq!(p.find(whole.to_str().unwrap()), Ok(whole.clone()));
        let up = p.0.join(r"two\..\two\tool.exe");
        assert!(p.find(up.to_str().unwrap()).is_err());
        for (bad, says) in
            [("own/a.ps1", "Run powershell"), ("own/b.py", "Run python"), ("own/c.bat", "Run cmd")]
        {
            p.at(bad);
            let e = p.find(&bad.replace("own", ".")).unwrap_err();
            assert!(e.contains(says) && e.contains("only an .exe"), "{e}");
        }
        let com = p.at("two/d.com");
        assert!(p.find(com.to_str().unwrap()).is_err_and(|e| e.contains("only an .exe")));
        for odd in ["", " tool", "tool ", "a\"b", "a*", "a\nb"] {
            assert!(p.find(odd).is_err(), "{odd:?}");
        }
        assert!(
            p.find(p.0.join(r"two\none.exe").to_str().unwrap())
                .is_err_and(|e| e.contains("there is no program"))
        );
    }
}
