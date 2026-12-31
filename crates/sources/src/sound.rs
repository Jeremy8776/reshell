//! How loud the sound of this computer is now, for bars that move with the music.
//!
//! Invariants:
//! - Only numbers from 0 to 1 leave this thread. The sound itself is overwritten within a tenth of a second and never written down.
//! - Without somebody who shows it nothing is listened to, and in silence neither: the sound is let go after two seconds of it,
//!   because Windows keeps a computer awake for whoever holds it. Then Windows says when a program begins to play.
//! - Nothing is told twice.
use crate::sound_out::{Capture, Output, Outputs, RATE};
use crate::spectrum::{Evened, Spectrum, fallen};
use crate::{Answer, TRY_AGAIN, Tell, Worker};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// The most bands that somebody can ask for.
pub const MOST_BANDS: u8 = 64;
/// About 30 readings a second.
const STEP: Duration = Duration::from_millis(33);
/// How long to listen to silence. Between two songs there is less.
const SILENCE: Duration = Duration::from_secs(2);
/// How often to look at the meter of Windows while a program holds the output and plays nothing.
const LOOK: Duration = Duration::from_millis(300);
/// After another output or another setting of it the first try can come too soon.
const SOON: Duration = Duration::from_secs(1);

/// All from 0 to 1, in hundredths.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loudness {
    pub level: f32,
    /// For each number of bands that somebody wants, from low to high tones.
    pub bands: BTreeMap<u8, Vec<f32>>,
}

pub enum Todo {
    /// Into how many bands. Several skins can want several numbers.
    Watch(BTreeSet<u8>),
    /// Another output is in use now.
    Output,
    /// A program has begun to play.
    Players,
}

pub struct Sound(Worker<Todo, Answer<Loudness>>);

impl Sound {
    pub fn new(tell: impl Fn(Answer<Loudness>) + Send + 'static) -> Sound {
        Sound(Worker::new("sound", work, Box::new(tell)))
    }
    /// From now on tell about it in these numbers of bands. With none, stop.
    pub fn watch(&mut self, bands: BTreeSet<u8>) {
        if !bands.is_empty() || self.0.started() {
            self.0.send(Todo::Watch(bands));
        }
    }
}

/// The bars as they stand now.
struct Bars {
    tones: Spectrum,
    now: Loudness,
}

impl Bars {
    fn new(wanted: &BTreeSet<u8>) -> Bars {
        let bands = wanted.iter().map(|n| (*n, vec![0.0; *n as usize])).collect();
        Bars { tones: Spectrum::new(RATE as f32), now: Loudness { level: 0.0, bands } }
    }
    /// So much time has gone by. `louder`: how many times as loud it is played as it came.
    fn step(&mut self, seconds: f32, louder: f32) {
        let tones = self.tones.tones(louder);
        self.now.level = fallen(self.now.level, self.tones.level(louder), seconds);
        for (n, bars) in &mut self.now.bands {
            let new = self.tones.bands(&tones, *n as usize);
            bars.iter_mut().zip(new).for_each(|(b, new)| *b = fallen(*b, new, seconds));
        }
    }
    /// Finer steps would only paint bars again that nobody sees move.
    fn shown(&self) -> Loudness {
        let round = |v: f32| (v * 100.0).round() / 100.0;
        let bands = self.now.bands.iter().map(|(n, b)| (*n, b.iter().map(|v| round(*v)).collect()));
        Loudness { level: round(self.now.level), bands: bands.collect() }
    }
}

/// What it has of Windows while somebody wants to know.
struct Ear {
    outputs: Outputs,
    output: Option<Output>,
    /// While something can be heard.
    capture: Option<Capture>,
    bars: Bars,
    evened: Evened,
    /// The last step, and the last time that there was anything to hear.
    step: Instant,
    heard: Instant,
}

impl Ear {
    fn new(own: Sender<Todo>, wanted: &BTreeSet<u8>) -> windows::core::Result<Ear> {
        let (outputs, now) = (Outputs::new(own)?, Instant::now());
        let (bars, evened) = (Bars::new(wanted), Evened::default());
        Ok(Ear { outputs, output: None, capture: None, bars, evened, step: now, heard: now })
    }

    /// Listen for one step, or find out whether there is anything to listen to. Says when to come back; `None`: when Windows calls.
    fn go(&mut self) -> windows::core::Result<Option<Duration>> {
        if self.output.is_none() {
            self.output = Some(self.outputs.find()?);
        }
        let Some(output) = &self.output else { return Ok(None) };
        let now = Instant::now();
        let Some(capture) = &self.capture else {
            if !output.busy() {
                return Ok(None);
            }
            if output.peak()? > 0.0 {
                (self.capture, self.evened) = (Some(Capture::begin(output)?), Evened::default());
                (self.step, self.heard) = (now, now);
                return Ok(Some(STEP));
            }
            return Ok(Some(LOOK));
        };
        let gone = now - self.step;
        // Something else has come in between.
        if gone < STEP / 2 {
            return Ok(Some(STEP - gone));
        }
        let (tones, mut most) = (&mut self.bars.tones, 0f32);
        let came = capture.read(&mut |all| tones.hear(all.inspect(|v| most = most.max(v.abs()))))?;
        if came == 0 {
            // Windows sends nothing at all while nobody plays.
            let missing = (gone.as_secs_f32().min(1.0) * RATE as f32) as usize;
            tones.hear(std::iter::repeat_n(0.0, missing));
        }
        if most > 0.0 {
            self.heard = now;
        }
        self.step = now;
        let gone = gone.as_secs_f32();
        let louder = self.evened.by(output.peak()?, most, gone);
        self.bars.step(gone, louder);
        if now - self.heard > SILENCE {
            self.capture = None;
            return Ok(Some(Duration::ZERO));
        }
        Ok(Some(STEP))
    }
}

fn work(line: Receiver<Todo>, own: Sender<Todo>, tell: Tell<Answer<Loudness>>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut wanted = BTreeSet::new();
    let mut ear: Option<Ear> = None;
    let mut told: Option<Answer<Loudness>> = None;
    let mut failures = 0;
    let mut wait: Option<Duration> = None;
    loop {
        let news = match wait {
            Some(t) => line.recv_timeout(t),
            None => line.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match news {
            Ok(Todo::Watch(new)) => {
                told = None;
                if let Some(e) = ear.as_mut().filter(|_| !new.is_empty()) {
                    e.bars.now.bands = Bars::new(&new).now.bands;
                } else {
                    (ear, failures) = (None, 0);
                }
                wanted = new;
            }
            Ok(Todo::Output) => {
                if let Some(e) = &mut ear {
                    // First the capture, which is of the old one.
                    e.capture = None;
                    e.output = None;
                }
            }
            Ok(Todo::Players) => {
                if let Some(o) = ear.as_mut().and_then(|e| e.output.as_mut())
                    && o.meet().is_err()
                {
                    ear = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if wanted.is_empty() {
            wait = None;
            continue;
        }
        let made = match ear.take() {
            Some(e) => Ok(e),
            None => Ear::new(own.clone(), &wanted),
        };
        let gone = made.and_then(|mut e| {
            let next = e.go();
            // Without an output it still hears when there is one again.
            e.capture = e.capture.take().filter(|_| next.is_ok());
            e.output = e.output.take().filter(|_| next.is_ok());
            let now = e.bars.shown();
            ear = Some(e);
            next.map(|next| (next, now))
        });
        let new = match gone {
            Ok((next, now)) => {
                (wait, failures) = (next, 0);
                Ok(now)
            }
            Err(e) => {
                failures += 1;
                wait = Some(if failures == 1 { SOON } else { TRY_AGAIN });
                if failures == 1 {
                    continue;
                }
                Err(format!("Windows gives no sound output to listen to: {}", e.message()))
            }
        };
        if told.as_ref() != Some(&new) {
            tell(new.clone());
            told = Some(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn tone(bars: &mut Bars, hz: f32, loud: f32, n: usize) {
        let turn = std::f32::consts::TAU * hz / RATE as f32;
        bars.tones.hear((0..n).map(|i| (turn * i as f32).sin() * loud));
    }

    #[test]
    fn bars_rise_with_a_tone_and_fall_to_nothing_after_it() {
        let mut b = Bars::new(&BTreeSet::from([4, 16]));
        tone(&mut b, 1000.0, 0.5, 8192);
        b.step(0.033, 1.0);
        let up = b.shown();
        assert!(up.level > 0.5, "{up:?}");
        assert_eq!(up.bands.iter().map(|(n, b)| (*n, b.len())).collect::<Vec<_>>(), [(4, 4), (16, 16)]);
        assert!(up.bands[&16].iter().any(|v| *v > 0.9));
        b.tones.hear(std::iter::repeat_n(0.0, 8192));
        b.step(0.033, 1.0);
        assert!(b.shown().level > 0.4 && b.shown().level < up.level, "it does not drop at once");
        (0..30).for_each(|_| b.step(0.033, 1.0));
        assert_eq!(b.shown(), Bars::new(&BTreeSet::from([4, 16])).shown());
    }

    #[test]
    fn what_is_told_comes_in_hundredths() {
        let mut b = Bars::new(&BTreeSet::from([3]));
        b.now = Loudness { level: 0.123456, bands: BTreeMap::from([(3, vec![0.999, 0.0049, 0.5])]) };
        let s = b.shown();
        assert_eq!((s.level, &s.bands[&3][..]), (0.12, &[1.0, 0.0, 0.5][..]));
    }

    #[test]
    fn nothing_runs_for_nobody() {
        let mut s = Sound::new(|_| panic!("nobody asked"));
        s.watch(BTreeSet::new());
        assert!(!s.0.started());
    }

    /// Needs a sound output on which nothing plays. The tone is so quiet that nobody hears it.
    #[test]
    #[ignore]
    fn it_wakes_up_with_a_tone_and_lets_go_after_it() {
        use crate::sound_out::tests::play;
        let (tx, rx) = channel();
        let mut s = Sound::new(move |n| _ = tx.send(n));
        s.watch(BTreeSet::from([8]));
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!((first.level, first.bands[&8].len()), (0.0, 8));
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err(), "in silence it says nothing more");
        let begin = Instant::now();
        play(1000.0, 0.002, Duration::from_millis(1500));
        let all: Vec<Loudness> = rx.try_iter().map(|a| a.unwrap()).collect();
        println!("{} readings in {:?}, such as {:?}", all.len(), begin.elapsed(), all[all.len() / 2]);
        assert!(all.len() <= 60);
        // 1,000 Hz is a little above the middle.
        assert!(all.iter().any(|l| l.bands[&8][4] > 0.15 && l.bands[&8][1] == 0.0 && l.bands[&8][7] == 0.0));
        let last = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(4)).ok()).last();
        assert!(last.is_none_or(|l| l.unwrap().bands[&8] == [0.0; 8]));
        s.watch(BTreeSet::new());
        play(1000.0, 0.002, Duration::from_millis(500));
        assert!(rx.try_recv().is_err(), "nobody listens any more");
    }
}
