//! Files into a ZIP file beside them, and all that is in one into a folder beside it. Windows takes them out, with its own questions,
//! its progress and the mark of files that come from the internet.
//!
//! Invariants:
//! - The files that go into a ZIP file stay as they are. When it cannot be finished, only the unfinished one goes, which was made here.
//! - A folder that only leads somewhere else is left out, so nothing comes in that was not chosen, and there is no way in a circle.
use crate::engine::Engine;
use crate::link::free;
use crate::progress::Progress;
use crate::undo::Step;
use crate::zip::Zip;
use crate::{Named, Person, Place, Problem, Question, Todo, Tried, cloud, find_all, name_of};
use reshell_sources::Stamp;
use std::collections::HashSet;
use std::fs::{File, Metadata};
use std::io::{BufWriter, ErrorKind};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// One thing that goes in.
struct Item {
    from: PathBuf,
    /// Its name in the archive.
    name: String,
    folder: bool,
    size: u64,
    when: (u16, u16),
}

pub(crate) fn compress(at: &Place, what: &[Named], person: &Person, steps: &mut Vec<Step>) -> Tried {
    let found = find_all(at, what)?.outermost();
    let Some(first) = found.paths.first() else { return Ok(()) };
    if found.paths.iter().any(|p| cloud::online(p)) && !(person.ask)(Question::Download) {
        return Ok(());
    }
    let all = items(&found.paths)?;
    let of = if first.is_dir() { name_of(first) } else { stem(first) };
    let (file, now) = free(first.parent().unwrap_or(first), &|n| format!("{of}{n}.zip"))?;
    let mut progress = Progress::new(person.windows, "Compressing", all.iter().map(|i| i.size).sum());
    let done = write(file, &all, &mut progress);
    drop(progress);
    let stamp = done.and_then(|_| Stamp::of(&now).map_err(|e| Problem::Other(e.to_string())));
    match stamp {
        Ok(stamp) => {
            steps.push(Step::Made { now, stamp });
            Ok(())
        }
        Err(e) => {
            // It is the unfinished one from a moment ago.
            let _ = std::fs::remove_file(&now);
            Err(e)
        }
    }
}

fn write(file: File, all: &[Item], progress: &mut Progress) -> Tried {
    let failed = |of: &str, e: std::io::Error| match e.kind() {
        ErrorKind::Interrupted => Problem::Stopped,
        ErrorKind::StorageFull => Problem::Other("There is not enough room on this disk.".into()),
        _ => Problem::Other(format!("\"{of}\" cannot go into the ZIP file, so there is none: {e}")),
    };
    let mut zip = Zip::new(BufWriter::with_capacity(1 << 18, file));
    for i in all {
        progress.now(&i.name);
        let done = if i.folder {
            zip.folder(&i.name, i.when)
        } else {
            File::open(&i.from)
                .and_then(|mut f| zip.file(&i.name, i.when, i.size, &mut f, &mut |n| progress.went(n)))
        };
        done.map_err(|e| failed(&i.name, e))?;
    }
    zip.end().map(|_| ()).map_err(|e| failed("The list of the files", e))
}

/// These and all that is in them, each folder before what is in it.
fn items(paths: &[PathBuf]) -> Result<Vec<Item>, Problem> {
    let mut out = vec![];
    let mut taken = HashSet::new();
    let mut left = vec![];
    for p in paths.iter().rev() {
        left.push((p.clone(), name_of(p)));
    }
    while let Some((from, name)) = left.pop() {
        let failed = |e| Problem::Other(format!("Windows cannot read \"{name}\": {e}"));
        let m = from.symlink_metadata().map_err(failed)?;
        if m.file_type().is_symlink() {
            continue;
        }
        // Two that were found in different folders can have one name.
        let name = (1..)
            .map(|n| if n == 1 { name.clone() } else { numbered(&name, n) })
            .find(|n| taken.insert(n.to_lowercase()))
            .unwrap_or_default();
        if m.is_dir() {
            let mut inside: Vec<PathBuf> = from
                .read_dir()
                .and_then(|all| all.map(|e| e.map(|e| e.path())).collect())
                .map_err(|e| Problem::Other(format!("Windows cannot read \"{name}\": {e}")))?;
            inside.sort_by(|a, b| b.cmp(a));
            left.extend(inside.into_iter().map(|p| {
                let its = format!("{name}/{}", name_of(&p));
                (p, its)
            }));
        }
        out.push(Item {
            when: when(&m),
            folder: m.is_dir(),
            size: if m.is_dir() { 0 } else { m.len() },
            from,
            name,
        });
    }
    if out.is_empty() {
        return Err(Problem::Other("This only leads somewhere else, and cannot go into a ZIP file.".into()));
    }
    Ok(out)
}

fn numbered(name: &str, n: usize) -> String {
    match name.rsplit_once('.').filter(|e| !e.0.is_empty() && !e.1.contains('/')) {
        Some((stem, ending)) => format!("{stem} ({n}).{ending}"),
        None => format!("{name} ({n})"),
    }
}

fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or(p.as_os_str()).to_string_lossy().into()
}

/// When it was changed, by the clock on the wall, as DOS wrote it: the date and the time.
fn when(m: &Metadata) -> (u16, u16) {
    let t = m.last_write_time();
    let t = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut all, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let known = unsafe {
        FileTimeToSystemTime(&t, &mut all)
            .and_then(|_| SystemTimeToTzSpecificLocalTime(None, &all, &mut here))
    };
    if known.is_err() || !(1980..2108).contains(&here.wYear) {
        // The first day that there is.
        return (1 << 5 | 1, 0);
    }
    let date = (here.wYear - 1980) << 9 | here.wMonth << 5 | here.wDay;
    (date, here.wHour << 11 | here.wMinute << 5 | (here.wSecond / 2))
}

pub(crate) fn extract(at: &Place, what: &[Named], person: &Person, steps: &mut Vec<Step>) -> Tried {
    let found = find_all(at, what)?;
    let zips: Vec<&PathBuf> =
        found.paths.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))).collect();
    if zips.is_empty() && !found.paths.is_empty() {
        return Err(Problem::Other(
            "Only ZIP files can be extracted here. \"More\" has what other programs offer.".into(),
        ));
    }
    if zips.iter().any(|p| cloud::online(p)) && !(person.ask)(Question::Download) {
        return Ok(());
    }
    for p in zips {
        let mut made = vec![];
        let mut e = Engine::new(person.windows)?;
        e.add(Todo::New { at: p.parent().unwrap_or(p).into(), name: stem(p), folder: true })?;
        let done = e.run(&mut made);
        let to = made.iter().find_map(Step::made).map(Path::to_path_buf);
        // Whatever comes now, the folder is new and can be taken back.
        steps.extend(made);
        done?;
        let Some(to) = to else { continue };
        let mut e = Engine::new(person.windows)?;
        e.unpack(p, &to)?;
        e.run(&mut vec![])?;
    }
    Ok(())
}
