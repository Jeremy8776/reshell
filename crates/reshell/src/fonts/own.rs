//! The fonts that a skin brings. They are kept in memory for this skin alone: Windows does not get to know them, and
//! another skin can have others with the same names.
//!
//! The rule for where they lie: beside `skin.toml`, as its pictures do, and for all skins of a pack in the folder
//! `fonts` of the pack. Those beside the skin come first.
use super::shape;
use crate::own::packs::pack_of;
use std::path::{Path, PathBuf};
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::*;

/// The folder in a pack.
pub const FOLDER: &str = "fonts";
/// Of one skin with its pack.
const MOST: usize = 40;
const MOST_TOGETHER: u64 = 64 << 20;
/// More files than this in a folder are not looked at.
const MOST_FILES: usize = 500;

/// The folders where a skin finds fonts, the nearest one first.
pub fn folders(skin: &Path) -> Vec<PathBuf> {
    let beside = skin.parent().map(PathBuf::from);
    beside.into_iter().chain(pack_of(skin).map(|p| p.join(FOLDER))).collect()
}

/// Font files in this folder, always in the same order.
pub fn files_in(folder: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().take(MOST_FILES);
    let named = |p: &PathBuf| p.file_name().is_some_and(|n| shape::is_font(&n.to_string_lossy()));
    let mut out: Vec<PathBuf> = all.map(|e| e.path()).filter(named).filter(|p| p.is_file()).collect();
    out.sort();
    out
}

/// All that a skin finds, with a number that is another one for each version of a file.
pub fn versions(skin: &Path) -> Vec<(PathBuf, u64)> {
    let all = folders(skin).into_iter().flat_map(|f| files_in(&f));
    all.map(|f| (crate::watch::stamp(f.metadata()), f)).map(|(v, f)| (f, v)).collect()
}

/// Reads one that has been looked at, or says why it cannot be used.
fn read(file: &Path, room: u64) -> std::result::Result<Vec<u8>, String> {
    use std::io::Read;
    let mut b = vec![];
    let from = std::fs::File::open(file).map_err(|e| format!("cannot be read: {e}"))?;
    from.take(shape::MOST_BYTES + 1).read_to_end(&mut b).map_err(|e| format!("cannot be read: {e}"))?;
    shape::looked_at(&b)?;
    if b.len() as u64 > room {
        return Err(format!("is too much: all fonts of a skin together can have {} MB", MOST_TOGETHER >> 20));
    }
    Ok(b)
}

#[derive(Default)]
pub struct Own {
    /// One for each folder.
    sets: Vec<IDWriteFontCollection>,
    /// The files that cannot be used, and why.
    pub bad: Vec<String>,
    /// Keeps the bytes for DirectWrite.
    from: Option<(IDWriteFactory5, IDWriteInMemoryFontFileLoader)>,
}

impl Drop for Own {
    fn drop(&mut self) {
        self.sets.clear();
        if let Some((factory, loader)) = self.from.take() {
            let _ = unsafe { factory.UnregisterFontFileLoader(&loader) };
        }
    }
}

impl Own {
    /// Those that lie with this skin.
    pub fn of(skin: &Path, factory: &IDWriteFactory5) -> Own {
        let mut out = Own::default();
        let (mut count, mut room) = (0, MOST_TOGETHER);
        for folder in folders(skin) {
            let mut good = vec![];
            for file in files_in(&folder) {
                count += 1;
                let read = if count > MOST {
                    Err(format!("is too much: a skin can bring {MOST} fonts"))
                } else {
                    read(&file, room)
                };
                match read {
                    Ok(b) => {
                        room -= b.len() as u64;
                        good.push((file, b));
                    }
                    Err(why) => out.leave_out(&file, &why),
                }
            }
            if !good.is_empty()
                && let Err(e) = out.add(factory, &good)
            {
                out.leave_out(&folder, &format!("has fonts that Windows cannot use: {}", e.message()));
            }
        }
        out
    }

    fn leave_out(&mut self, file: &Path, why: &str) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        self.bad.push(format!("{name} {why}"));
    }

    /// The fonts of one folder, which have been looked at.
    pub fn add<B: AsRef<[u8]>>(&mut self, factory: &IDWriteFactory5, files: &[(PathBuf, B)]) -> Result<()> {
        unsafe {
            if self.from.is_none() {
                let loader = factory.CreateInMemoryFontFileLoader()?;
                factory.RegisterFontFileLoader(&loader)?;
                self.from = Some((factory.clone(), loader));
            }
            let Some((_, loader)) = self.from.clone() else { return Ok(()) };
            let set = factory.CreateFontSetBuilder()?;
            let mut any = false;
            for (file, b) in files {
                let b = b.as_ref();
                // Without an owner of the bytes, DirectWrite makes a copy.
                let one =
                    loader.CreateInMemoryFontFileReference(factory, b.as_ptr().cast(), b.len() as u32, None);
                match one.and_then(|f| set.AddFontFile(&f)) {
                    Ok(()) => any = true,
                    Err(_) => self.leave_out(file, "is a font that Windows cannot use"),
                }
            }
            if any {
                let all = factory.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?;
                self.sets.push(all.cast()?);
            }
            Ok(())
        }
    }

    /// The nearest folder that has a family of this name.
    pub fn with(&self, family: &str) -> Option<&IDWriteFontCollection> {
        self.sets.iter().find(|c| has(c, family))
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.sets.len()
    }
}

pub fn has(all: &IDWriteFontCollection, family: &str) -> bool {
    let (mut at, mut there) = (0, BOOL(0));
    let done = unsafe { all.FindFamilyName(&HSTRING::from(family), &mut at, &mut there) };
    done.is_ok() && there.as_bool()
}
