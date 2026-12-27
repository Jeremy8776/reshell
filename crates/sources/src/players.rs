//! The programs that play something, as Windows knows them.
use crate::media::{Player, Todo};
use crate::wait::wait;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::Sender;
use std::time::Duration;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, IShellItem, KF_FLAG_DEFAULT, SHCreateItemInKnownFolder, SIGDN_NORMALDISPLAY,
};
use windows::core::{HSTRING, Interface, Result};
use windows_future::IAsyncOperation;

/// No cover needs more. A player could hand over anything.
const MOST_BYTES: u64 = 8 * 1024 * 1024;
/// Letters of a title. Some players put a whole description there.
const MOST_LETTERS: usize = 500;
/// Windows counts time in steps of 100 nanoseconds.
const SECOND: i64 = 10_000_000;

/// Title, artist and album.
type Song = [String; 3];

/// One player, with what it last said.
pub struct Held {
    pub session: Session,
    pub number: u32,
    id: String,
    app: String,
    song: Song,
    /// What the cover is called, and the file itself until it has been handed on.
    pub cover: Option<(u64, Vec<u8>)>,
    playing: bool,
    line: Line,
    /// To stop listening: song, state, and time.
    marks: (Option<i64>, Option<i64>, Option<i64>),
}

/// How far a song is, and when that was so. In Windows' own steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line {
    pub at: i64,
    pub long: i64,
    pub when: i64,
    pub speed: f64,
}

impl Line {
    /// Players say it now and then. In between it goes on by itself.
    fn now(&self, playing: bool, clock: i64) -> i64 {
        let since = clock - self.when;
        // Some players leave the time empty, and one that has said nothing for a day has gone to sleep.
        let sound = self.when > 0 && (0..86_400 * SECOND).contains(&since);
        let gone = if playing && sound { (since as f64 * self.speed) as i64 } else { 0 };
        let at = (self.at + gone).max(0);
        if self.long > 0 { at.min(self.long) } else { at }
    }
    /// Until the next whole second. `None`: it stands still, or has come to its end.
    fn next(&self, playing: bool, clock: i64) -> Option<Duration> {
        let at = self.now(playing, clock);
        let goes = playing && self.when > 0 && self.speed > 0.0 && !(self.long > 0 && at >= self.long);
        let left = (SECOND - at % SECOND) as f64 / self.speed / SECOND as f64;
        // A little later, or it would still be the same second.
        goes.then(|| Duration::from_secs_f64(left.clamp(0.1, 1.0)) + Duration::from_millis(5))
    }
}

pub fn clock() -> i64 {
    let t = unsafe { GetSystemTimePreciseAsFileTime() };
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}

fn short(s: Result<HSTRING>) -> String {
    s.map(|s| s.to_string_lossy().trim().chars().take(MOST_LETTERS).collect()).unwrap_or_default()
}

fn song(p: &Properties) -> Song {
    [short(p.Title()), short(p.Artist()), short(p.AlbumTitle())]
}

fn plays(s: &Session) -> bool {
    s.GetPlaybackInfo().is_ok_and(|i| i.PlaybackStatus() == Ok(Status::Playing))
}

/// Which of these is the player that plays or not, with this song. The song is only asked for when it must be.
fn pick(all: &[(usize, bool, &Song)], playing: bool, song: impl FnOnce() -> Option<Song>) -> Option<usize> {
    let mut left: Vec<_> = all.iter().filter(|a| a.1 == playing).collect();
    if left.is_empty() {
        left = all.iter().collect();
    }
    let named = if left.len() > 1 { song() } else { None };
    let same = left.iter().find(|a| named.as_ref() == Some(a.2));
    same.or(left.first()).map(|a| a.0)
}

/// What people call the program, from the list of all programs.
fn name_of(id: &str) -> String {
    let named = || unsafe {
        let item: IShellItem =
            SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, &HSTRING::from(id)).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let out = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        out.filter(|n| !n.is_empty())
    };
    named().unwrap_or_else(|| plain(id))
}

/// Something to read when Windows has no name for it: `C:\x\Player.exe` is Player, and `Maker.Player_8wek!App` too.
fn plain(id: &str) -> String {
    let file = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let package = file.split_once('!').map(|p| p.0.split('_').next().unwrap_or(p.0));
    let name = package.map_or(file, |p| p.rsplit('.').next().unwrap_or(p));
    let end = name.len().saturating_sub(4);
    let program = name.get(end..).is_some_and(|e| e.eq_ignore_ascii_case(".exe"));
    if program { name[..end].into() } else { name.into() }
}

fn cover(from: Result<IRandomAccessStreamReference>) -> Option<(u64, Vec<u8>)> {
    let stream = wait(from.ok()?.OpenReadAsync()).ok()?;
    let size = stream.Size().ok().filter(|s| (1..=MOST_BYTES).contains(s))?;
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let got = wait(reader.LoadAsync(size as u32).and_then(|l| l.cast::<IAsyncOperation<u32>>())).ok()?;
    let mut bytes = vec![0; got as usize];
    let read = reader.ReadBytes(&mut bytes);
    // Not left to the end of the reader, because some players keep the picture in a file that they want back.
    let _ = reader.Close();
    read.ok()?;
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    Some((h.finish(), bytes))
}

impl Held {
    pub fn new(session: Session, number: u32, own: &Sender<Todo>) -> Held {
        let news = |what: fn(u32) -> Todo| {
            let own = own.clone();
            move || {
                let _ = own.send(what(number));
                Ok(())
            }
        };
        let (song, state) = (news(Todo::Song), news(Todo::State));
        let marks = (
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| song())).ok(),
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| state())).ok(),
            None,
        );
        let id = session.SourceAppUserModelId().map(|i| i.to_string_lossy()).unwrap_or_default();
        let mut held = Held {
            number,
            app: name_of(&id),
            id,
            song: Song::default(),
            cover: None,
            playing: false,
            line: Line::default(),
            marks,
            session,
        };
        held.read_song();
        held.read_state();
        held
    }

    /// Players say often how far they are, many every second. So that is only heard while somebody shows it.
    pub fn follow_time(&mut self, on: bool, own: &Sender<Todo>) {
        if on && self.marks.2.is_none() {
            let (own, number) = (own.clone(), self.number);
            let news = TypedEventHandler::new(move |_, _| {
                let _ = own.send(Todo::State(number));
                Ok(())
            });
            self.marks.2 = self.session.TimelinePropertiesChanged(&news).ok();
        } else if !on && let Some(mark) = self.marks.2.take() {
            let _ = self.session.RemoveTimelinePropertiesChanged(mark);
        }
    }

    pub fn read_song(&mut self) {
        // One that does not answer keeps what it said.
        let Ok(p) = wait(self.session.TryGetMediaPropertiesAsync()) else { return };
        self.song = song(&p);
        self.cover = cover(p.Thumbnail());
    }

    pub fn read_state(&mut self) {
        self.playing = plays(&self.session);
        let speed = self.session.GetPlaybackInfo().and_then(|i| i.PlaybackRate()).and_then(|r| r.Value());
        let line = || -> Result<Line> {
            let t = self.session.GetTimelineProperties()?;
            let start = t.StartTime()?.Duration;
            Ok(Line {
                at: t.Position()?.Duration - start,
                long: t.EndTime()?.Duration - start,
                when: t.LastUpdatedTime()?.UniversalTime,
                speed: speed.ok().filter(|s| s.is_finite() && (0.0..=16.0).contains(s)).unwrap_or(1.0),
            })
        };
        self.line = line().unwrap_or_default();
    }

    /// `position`: somebody wants to know how far it is.
    pub fn player(&self, position: bool, clock: i64) -> Player {
        // A stream has no length, and some players say nothing about time at all.
        let timed = self.line.long > 0 || self.line.at > 0;
        let [title, artist, album] = self.song.clone();
        let at = (position && timed).then_some((self.line.now(self.playing, clock) / SECOND) as u32);
        Player {
            id: self.id.clone(),
            app: self.app.clone(),
            title,
            artist,
            album,
            playing: self.playing,
            position: at,
            length: (self.line.long > 0).then_some((self.line.long / SECOND) as u32),
            cover: self.cover.as_ref().map(|c| c.0),
        }
    }
    pub fn next(&self, clock: i64) -> Option<Duration> {
        self.line.next(self.playing, clock)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let s = &self.session;
        let _ = self.marks.0.map(|m| s.RemoveMediaPropertiesChanged(m));
        let _ = self.marks.1.map(|m| s.RemovePlaybackInfoChanged(m));
        let _ = self.marks.2.map(|m| s.RemoveTimelinePropertiesChanged(m));
    }
}

/// Windows' list of players, with somebody who listens to it.
pub struct List {
    pub manager: Manager,
    marks: [Option<i64>; 2],
}

impl List {
    pub fn new(own: &Sender<Todo>) -> Result<List> {
        let manager = wait(Manager::RequestAsync())?;
        let (one, two) = (own.clone(), own.clone());
        let players = TypedEventHandler::new(move |_, _| {
            let _ = one.send(Todo::Players);
            Ok(())
        });
        let in_use = TypedEventHandler::new(move |_, _| {
            let _ = two.send(Todo::Players);
            Ok(())
        });
        let marks = [manager.SessionsChanged(&players).ok(), manager.CurrentSessionChanged(&in_use).ok()];
        Ok(List { manager, marks })
    }
    pub fn sessions(&self) -> Vec<Session> {
        self.manager.GetSessions().map(|all| all.into_iter().collect()).unwrap_or_default()
    }
    /// The place of the player in use among these.
    pub fn in_use(&self, all: &[Held]) -> Option<usize> {
        // It is an error when there is none.
        let s = self.manager.GetCurrentSession().ok()?;
        let id = s.SourceAppUserModelId().ok()?.to_string_lossy();
        // Two windows of one player have the same name, and Windows gives us a new object each time. So what they
        // say has to tell them apart.
        let same: Vec<_> = all
            .iter()
            .enumerate()
            .filter(|(_, h)| h.id == id)
            .map(|(i, h)| (i, h.playing, &h.song))
            .collect();
        pick(&same, plays(&s), || wait(s.TryGetMediaPropertiesAsync()).ok().map(|p| song(&p)))
    }
}

impl Drop for List {
    fn drop(&mut self) {
        let _ = self.marks[0].map(|m| self.manager.RemoveSessionsChanged(m));
        let _ = self.marks[1].map(|m| self.manager.RemoveCurrentSessionChanged(m));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_goes_on_between_two_messages() {
        let line = Line { at: 10 * SECOND, long: 60 * SECOND, when: 1000 * SECOND, speed: 1.0 };
        let at = |l: Line, playing, clock| l.now(playing, clock * SECOND) / SECOND;
        assert_eq!([at(line, true, 1005), at(line, false, 1005), at(line, true, 1100)], [15, 10, 60]);
        assert_eq!(at(Line { speed: 2.0, ..line }, true, 1005), 20);
        // A clock that was set back, a time that was never filled in, and a player that sleeps.
        assert_eq!(
            [at(line, true, 900), at(Line { when: 0, ..line }, true, 1005), at(line, true, 90_000)],
            [10; 3]
        );
        assert_eq!(at(Line { long: 0, ..line }, true, 1100), 110);
    }

    #[test]
    fn the_next_second_is_waited_for() {
        let line = Line { at: 10 * SECOND, long: 60 * SECOND, when: 1000 * SECOND, speed: 1.0 };
        let next =
            |l: Line, playing, tenths: i64| l.next(playing, tenths * SECOND / 10).map(|d| d.as_millis());
        assert_eq!(next(line, true, 10_003), Some(705));
        assert_eq!(next(line, true, 10_000), Some(1005));
        assert_eq!([next(line, false, 10_003), next(line, true, 11_000)], [None; 2]);
        assert_eq!(next(Line { speed: 0.0, ..line }, true, 10_003), None);
        assert_eq!(next(Line { when: 0, ..line }, true, 10_003), None);
    }

    #[test]
    fn two_players_of_one_program_are_told_apart() {
        let [one, two, other] =
            ["one", "two", "other"].map(|t| [t.to_string(), String::new(), String::new()]);
        let never = || -> Option<Song> { panic!("asked for the song") };
        assert_eq!(pick(&[], true, never), None);
        assert_eq!(pick(&[(4, false, &one)], true, never), Some(4));
        assert_eq!(pick(&[(0, false, &one), (2, true, &two)], true, never), Some(2));
        let both = [(0, true, &one), (2, true, &two)];
        assert_eq!(pick(&both, true, || Some(two.clone())), Some(2));
        // Neither says yet that it stopped.
        assert_eq!(pick(&both, false, || Some(two.clone())), Some(2));
        // A song that is newer than what we know, and no answer.
        assert_eq!([pick(&both, true, || Some(other)), pick(&both, true, || None)], [Some(0); 2]);
    }

    #[test]
    fn a_program_without_a_name_gets_one() {
        for (id, name) in [
            ("Spotify.exe", "Spotify"),
            (r"C:\Programs\VLC\vlc.EXE", "vlc"),
            ("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "ZuneMusic"),
            ("Chrome", "Chrome"),
            ("é", "é"),
            ("", ""),
        ] {
            assert_eq!(plain(id), name, "{id}");
        }
    }
}
