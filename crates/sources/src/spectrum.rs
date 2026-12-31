//! From sound to a few numbers from 0 to 1: how loud it is, from low to high tones. Nothing but arithmetic, without Windows.
//!
//! Each step goes one way only: no sound can be made of these numbers again. A fast Fourier transform of the last moment gives
//! the strength of each tone, and a band has the strongest of its tones. Ears hear twice as much as one step more and high tones
//! as louder than they are, so it is counted in decibels, and high tones get some more of them.
use std::f32::consts::PI;

/// Values of the sound that are looked at together. At 48,000 a second that is the last 85 ms, and tones 12 Hz apart.
pub(crate) const SIZE: usize = 4096;
/// The lowest and the highest tone that a band is about, in Hz.
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 16_000.0;
/// Decibels at which a band shows nothing, and at which it is full. A tone as loud as can be has 0.
const NOTHING: f32 = -65.0;
const FULL: f32 = -15.0;
/// Decibels more for each octave above 1,000 Hz, and less below. Music has about so much less of high tones.
const TILT: f32 = 3.0;
/// The same for the whole sound, where many tones add up.
const LEVEL_NOTHING: f32 = -50.0;
const LEVEL_FULL: f32 = -6.0;
/// How much a bar falls in a second at most. It rises at once.
const FALL: f32 = 1.8;

pub(crate) struct Spectrum {
    rate: f32,
    /// The last values, as a ring. `at` is the oldest one.
    last: Vec<f32>,
    at: usize,
    /// Fades the ends out, or their cut would sound like many tones.
    window: Vec<f32>,
    /// Points on a circle, for the transform.
    turns: Vec<(f32, f32)>,
}

impl Spectrum {
    pub(crate) fn new(rate: f32) -> Spectrum {
        let part = |i: usize| 2.0 * PI * i as f32 / SIZE as f32;
        Spectrum {
            rate,
            last: vec![0.0; SIZE],
            at: 0,
            window: (0..SIZE).map(|i| 0.5 - 0.5 * part(i).cos()).collect(),
            turns: (0..SIZE / 2).map(|i| (part(i).cos(), -part(i).sin())).collect(),
        }
    }

    pub(crate) fn hear(&mut self, all: impl Iterator<Item = f32>) {
        for v in all {
            // A driver could give anything.
            self.last[self.at] = if v.is_finite() { v.clamp(-4.0, 4.0) } else { 0.0 };
            self.at = (self.at + 1) % SIZE;
        }
    }

    /// How loud all of it together is, over the last quarter of what is looked at and so many times as loud.
    pub(crate) fn level(&self, louder: f32) -> f32 {
        let n = SIZE / 4;
        let sum: f32 = (1..=n).map(|i| self.last[(self.at + SIZE - i) % SIZE].powi(2)).sum();
        let db = 10.0 * (sum * louder * louder / n as f32).max(1e-12).log10();
        ((db - LEVEL_NOTHING) / (LEVEL_FULL - LEVEL_NOTHING)).clamp(0.0, 1.0)
    }

    /// The strength of each tone, so many times as loud. One that is as loud as can be has 1.
    pub(crate) fn tones(&self, louder: f32) -> Vec<f32> {
        let mut all: Vec<(f32, f32)> =
            (0..SIZE).map(|i| (self.last[(self.at + i) % SIZE] * self.window[i], 0.0)).collect();
        transform(&mut all, &self.turns);
        // Half of a tone is at the other end, and the window takes another half.
        all[..SIZE / 2].iter().map(|(re, im)| re.hypot(*im) * louder * 4.0 / SIZE as f32).collect()
    }

    /// The tones in so many bands, each as wide to the ear as the others.
    pub(crate) fn bands(&self, tones: &[f32], n: usize) -> Vec<f32> {
        let edge = |i: usize| LOWEST * (HIGHEST / LOWEST).powf(i as f32 / n as f32);
        let place = |hz: f32| (hz * SIZE as f32 / self.rate).min(tones.len() as f32 - 1.0);
        let one = |i: usize| {
            let (from, to) = (edge(i), edge(i + 1));
            let (a, b) = (place(from).ceil() as usize, place(to).ceil() as usize);
            let middle = (from * to).sqrt();
            // The lowest bands can be so narrow that no tone is right in them. Then it is between two.
            let at = place(middle);
            let (low, share) = (at as usize, at.fract());
            let between = tones[low] * (1.0 - share) + tones[(low + 1).min(tones.len() - 1)] * share;
            let loudest = tones[a.min(b)..b].iter().copied().fold(between, f32::max);
            let db = 20.0 * loudest.max(1e-6).log10() + TILT * (middle / 1000.0).log2();
            ((db - NOTHING) / (FULL - NOTHING)).clamp(0.0, 1.0)
        };
        (0..n).map(one).collect()
    }
}

/// The fast Fourier transform after Cooley and Tukey, in place. The length is a power of two, and twice that of `turns`.
fn transform(all: &mut [(f32, f32)], turns: &[(f32, f32)]) {
    let n = all.len();
    debug_assert!(n.is_power_of_two() && turns.len() * 2 == n);
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            all.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        let step = n / (2 * half);
        for start in (0..n).step_by(2 * half) {
            for i in 0..half {
                let (c, s) = turns[i * step];
                let (a, b) = (all[start + i], all[start + i + half]);
                let t = (b.0 * c - b.1 * s, b.0 * s + b.1 * c);
                all[start + i] = (a.0 + t.0, a.1 + t.1);
                all[start + i + half] = (a.0 - t.0, a.1 - t.1);
            }
        }
        half *= 2;
    }
}

/// Makes the sound as loud again as the programs play it. What comes to us can be much quieter: the output has effects of its own,
/// and some have the volume in it. Bars that nearly vanish then would say little about the music.
#[derive(Default)]
pub(crate) struct Evened {
    /// The loudest of about the last second, as it is played and as it comes to us.
    played: f32,
    came: f32,
}

impl Evened {
    pub(crate) fn by(&mut self, played: f32, came: f32, seconds: f32) -> f32 {
        let stays = 0.5f32.powf(seconds);
        (self.played, self.came) = (played.max(self.played * stays), came.max(self.came * stays));
        // Never quieter, and not without end: at the lowest volume there is little left but noise.
        if self.came > 0.0 { (self.played / self.came).clamp(1.0, 100.0) } else { 1.0 }
    }
}

/// `old` after so many seconds, on its way to `new`: up at once, and down no faster than an eye likes to follow.
pub(crate) fn fallen(old: f32, new: f32, seconds: f32) -> f32 {
    new.max(old - FALL * seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn heard(tones: &[(f32, f32)]) -> Spectrum {
        let mut s = Spectrum::new(RATE);
        let at =
            |i: usize| tones.iter().map(|(hz, loud)| (2.0 * PI * hz * i as f32 / RATE).sin() * loud).sum();
        // Not a whole ring, so that it begins somewhere in the middle.
        s.hear((0..SIZE * 3 + 1000).map(at));
        s
    }
    fn loudest(all: &[f32]) -> usize {
        (0..all.len()).max_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap()
    }
    /// The band that a tone belongs to.
    fn band(hz: f32, n: usize) -> usize {
        ((hz / LOWEST).ln() / (HIGHEST / LOWEST).ln() * n as f32) as usize
    }

    #[test]
    fn a_tone_is_found_where_it_is_and_as_loud_as_it_is() {
        for hz in [93.75, 440.0, 1000.0, 5000.0, 12_000.0] {
            let s = heard(&[(hz, 0.5)]);
            let tones = s.tones(1.0);
            let found = loudest(&tones) as f32 * RATE / SIZE as f32;
            assert!((found - hz).abs() <= RATE / SIZE as f32, "{hz} was found at {found}");
            // Between two places the window lets a little less through.
            let loud = tones[loudest(&tones)];
            assert!((0.42..=0.501).contains(&loud), "{hz}: {loud}");
        }
        let exact = heard(&[(93.75, 1.0)]).tones(1.0);
        assert!((exact[8] - 1.0).abs() < 0.01 && exact[30] < 0.001, "{} {}", exact[8], exact[30]);
    }

    #[test]
    fn a_tone_stands_out_in_its_own_band() {
        for n in [1, 5, 16, 32, 64] {
            for hz in [60.0, 250.0, 1000.0, 7000.0] {
                let s = heard(&[(hz, 0.05)]);
                let bands = s.bands(&s.tones(1.0), n);
                assert_eq!(bands.len(), n);
                // At the edge of two both have it.
                let found = loudest(&bands);
                assert!(found.abs_diff(band(hz, n)) <= 1, "{hz} in {n}: {found}");
            }
        }
        let s = heard(&[(100.0, 0.3), (4000.0, 0.1)]);
        let bands = s.bands(&s.tones(1.0), 16);
        let (low, high) = (bands[band(100.0, 16)], bands[band(4000.0, 16)]);
        assert!(low > 0.5 && high > 0.5 && bands[band(800.0, 16)] < 0.2, "{bands:?}");
    }

    #[test]
    fn silence_is_nothing_and_the_loudest_is_one() {
        let s = heard(&[]);
        assert_eq!((s.level(1.0), s.bands(&s.tones(1.0), 8)), (0.0, vec![0.0; 8]));
        let s = heard(&[(1000.0, 1.0)]);
        assert_eq!((s.level(1.0), s.bands(&s.tones(1.0), 1)), (1.0, vec![1.0]));
        let quiet = heard(&[(1000.0, 0.02)]).level(1.0);
        assert!((0.1..0.5).contains(&quiet), "{quiet}");
        // A driver that gives nonsense breaks nothing.
        let mut s = Spectrum::new(RATE);
        s.hear([f32::NAN, f32::INFINITY, 1e30].into_iter());
        assert!(
            s.level(1.0).is_finite() && s.bands(&s.tones(1.0), 64).iter().all(|b| (0.0..=1.0).contains(b))
        );
    }

    #[test]
    fn slower_sound_cards_have_bands_too() {
        // High bands lie past what there is at 8,000 a second.
        let mut s = Spectrum::new(8000.0);
        s.hear((0..SIZE).map(|i| (2.0 * PI * 1000.0 * i as f32 / 8000.0).sin() * 0.1));
        let bands = s.bands(&s.tones(1.0), 32);
        assert!(loudest(&bands).abs_diff(band(1000.0, 32)) <= 1, "{bands:?}");
    }

    #[test]
    fn a_quiet_output_has_the_same_bars() {
        let mut e = Evened::default();
        assert_eq!(e.by(0.5, 0.0, 0.03), 1.0, "nothing has come yet");
        let by = e.by(0.5, 0.05, 0.03);
        assert!((by - 10.0).abs() < 0.01, "{by}");
        // Between two beats neither is loud, and that changes nothing.
        let between = e.by(0.1, 0.012, 0.03);
        assert!((between - by).abs() < 0.01, "{between}");
        assert_eq!(Evened::default().by(0.1, 0.2, 0.03), 1.0);
        assert_eq!(Evened::default().by(1.0, 1e-6, 0.03), 100.0);
    }

    #[test]
    fn a_bar_rises_at_once_and_falls_slowly() {
        assert_eq!(fallen(0.2, 0.9, 0.03), 0.9);
        let after = fallen(0.9, 0.0, 0.1);
        assert!((after - 0.72).abs() < 1e-5, "{after}");
        assert_eq!(fallen(0.1, 0.0, 1.0), 0.0);
    }
}
