//! Set the sound outputs once, for a layout that says which one is in use and how loud it is. Nothing is watched.
//!
//! Invariants:
//! - How everything was is read before anything is changed, so that there is a way back.
//! - The volume comes first and the output after it, so nothing is too loud for a moment.
//! - Whoever asks waits for the answer, but never longer than [`LONGEST`].
use super::held::Held;
use super::{Mixed, Voice};
use std::sync::mpsc::channel;
use std::time::Duration;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// It takes a few milliseconds, unless the sound of Windows hangs.
const LONGEST: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    /// What Windows calls it.
    pub id: String,
    pub name: String,
    /// In per cent.
    pub volume: u8,
    pub muted: bool,
}

/// What came of it.
#[derive(Debug, Default, PartialEq)]
pub struct Done {
    /// The output that was in use, and then the others that were changed, as they were.
    pub was: Vec<Output>,
    /// The names of those that are not there, or that Windows did not change.
    pub not: Vec<String>,
}

fn output(v: &Voice) -> Output {
    let volume = (v.level * 100.0).round().clamp(0.0, 100.0) as u8;
    Output { id: v.id.clone(), name: v.name.clone(), volume, muted: v.muted }
}

/// The one in use first, then those among `to`.
fn before(all: &[Voice], to: &[Output]) -> Vec<Output> {
    let touched = |v: &&Voice| !v.on && to.iter().any(|t| t.id == v.id);
    all.iter().filter(|v| v.on).chain(all.iter().filter(touched)).map(output).collect()
}

fn aside<T: Send + 'static>(f: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    let (tx, rx) = channel();
    let work = move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = tx.send(f());
    };
    std::thread::Builder::new().name("outputs".into()).spawn(work).ok()?;
    rx.recv_timeout(LONGEST).ok().flatten()
}

/// The output that is in use. `None`: there is none, or Windows does not say.
pub fn now() -> Option<Output> {
    aside(|| Held::outputs().ok()?.mixed().outputs.iter().find(|o| o.on).map(output))
}

/// Each of these as it says, and the first one in use. `None`: Windows does not answer.
pub fn set(to: Vec<Output>) -> Option<Done> {
    aside(move || {
        let held = Held::outputs().ok()?;
        let Mixed { outputs: all, .. } = held.mixed();
        let mut done = Done { was: before(&all, &to), not: vec![] };
        for (i, t) in to.iter().enumerate() {
            let Some(is) = all.iter().find(|v| v.id == t.id) else {
                done.not.push(t.name.clone());
                continue;
            };
            let was = output(is);
            let volume = was.volume == t.volume || held.level(&t.id, f32::from(t.volume.min(100)) / 100.0);
            let muted = was.muted == t.muted || held.mute(&t.id);
            let used = i > 0 || is.on || held.choose(&t.id);
            if !(volume && muted && used) {
                done.not.push(t.name.clone());
            }
        }
        Some(done)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_there_is_known_before_anything_changes() {
        let one = |id: &str, on| Voice { id: id.into(), name: id.into(), level: 0.404, on, muted: false };
        let to = |id: &str| Output { id: id.into(), ..Output::default() };
        let all = [one("a", false), one("b", true), one("c", false)];
        let ids = |to: &[Output]| before(&all, to).iter().map(|o| o.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&[to("c")]), ["b", "c"]);
        assert_eq!(ids(&[to("b"), to("gone")]), ["b"]);
        assert_eq!(before(&all, &[])[0].volume, 40);
    }

    /// Needs a sound output. Sets what is set already, so nobody hears a difference.
    #[test]
    #[ignore]
    fn what_is_set_already_stays() {
        let begun = std::time::Instant::now();
        let is = now().expect("an output is in use");
        println!("{is:?} after {:?}", begun.elapsed());
        let gone = Output { id: "nothing".into(), name: "Gone".into(), ..Output::default() };
        let done = set(vec![is.clone(), gone]).unwrap();
        println!("all after {:?}", begun.elapsed());
        assert_eq!(done, Done { was: vec![is.clone()], not: vec!["Gone".into()] });
        assert_eq!(now(), Some(is));
    }
}
