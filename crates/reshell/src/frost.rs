//! What frosted glass is made of: numbers and pixels, shared by the screen (`draw/frost.rs`) and by `--render` (`flat`).
//!
//! From behind to the front: the blurred picture with stronger colours and evened light, a grain, the panel's own background as the
//! tint, and light in the edge. Why it is done this way, and where the numbers come from, is in docs/FROST.md.
//!
//! Invariant: the light is evened last, right below the tint. So whatever is behind, the ground of a text stays within what
//! `reshell_skin::faint` counts with. The grain is neither light nor dark on the whole.
use reshell_skin::frost::Light;

/// A tint takes the colour out of what is behind it as much as its light. This gives the colour back and leaves the light as it was, so a
/// light panel stays light and a dark one dark, and the picture is still in it.
pub const VIVID: f32 = 3.61;
/// How far Windows blurs what is behind a window, as a deviation in pixels. Only for a picture; on the screen Windows does it.
pub const SOFT: f32 = 30.0;

/// How deep the light goes into the edge, in pixels of the skin.
const DEEP: u8 = 10;
/// How bright the edge is where the light comes from.
const LIGHT: f32 = 0.35;
/// The same light at the upper left, across the middle, and where it leaves again at the lower right.
pub const ACROSS: [f32; 3] = [1.0, 0.3, 0.7];

/// The light in the edge as lines on top of each other, all from the outer side inwards: how wide, in pixels of the skin, and how
/// opaque where the light comes from. Each adds what is missing, so there is no seam between two of them.
pub fn lines() -> impl Iterator<Item = (f32, f32)> {
    let at = |deep: u8| LIGHT * (1.0 - f32::from(deep) / f32::from(DEEP)).powi(2);
    (0..DEEP).rev().map(move |i| (f32::from(i + 1), (at(i) - at(i + 1)) / (1.0 - at(i + 1))))
}

/// The side of the grain, which is laid side by side.
pub const GRAIN: u32 = 256;
/// How much the grain differs from dot to dot, of 255. The tint takes more than half of it away.
const ROUGH: f32 = 13.0;

/// Dots of white and of black with a little opacity, so all of it together is neither lighter nor darker. Premultiplied BGRA. One dot is
/// one pixel of the screen, whatever its scale, or it would look like sand.
pub fn grain() -> Vec<u8> {
    let mut seed = 0x9e37_79b9_u32;
    let mut next = || {
        // Xorshift: the same grain every time.
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let mut out = Vec::with_capacity((GRAIN * GRAIN * 4) as usize);
    for _ in 0..GRAIN * GRAIN {
        // Three together come close enough to a bell curve, with a deviation of a half.
        let bell = (next() + next() + next() - 1.5) * 2.0 * ROUGH;
        let a = bell.abs().round() as u8;
        out.extend(if bell > 0.0 { [a, a, a, a] } else { [0, 0, 0, a] });
    }
    out
}

/// Blur a whole picture, BGRA without see-through, as `SOFT` says. Three plain means after each other are nearly a bell curve.
pub fn soften(px: &mut [u8], (w, h): (usize, usize), sigma: f32) {
    let reach = ((sigma * sigma + 0.25).sqrt() - 0.5).round() as usize;
    if reach == 0 || w == 0 || h == 0 {
        return;
    }
    let mut line = vec![[0u8; 3]; w.max(h)];
    for _ in 0..3 {
        (0..h).for_each(|y| mean(px, &mut line[..w], |x| (y * w + x) * 4, reach));
        (0..w).for_each(|x| mean(px, &mut line[..h], |y| (y * w + x) * 4, reach));
    }
}

/// Each pixel of one row or column becomes the mean of those around it. Beyond the end the last one goes on.
fn mean(px: &mut [u8], line: &mut [[u8; 3]], at: impl Fn(usize) -> usize, reach: usize) {
    let last = line.len() - 1;
    for (i, l) in line.iter_mut().enumerate() {
        l.copy_from_slice(&px[at(i)..][..3]);
    }
    let many = (2 * reach + 1) as u32;
    for c in 0..3 {
        let one = |i: isize| u32::from(line[i.clamp(0, last as isize) as usize][c]);
        let r = reach as isize;
        let mut sum: u32 = (-r..=r).map(one).sum();
        for i in 0..=last {
            px[at(i) + c] = ((sum + many / 2) / many) as u8;
            sum = sum + one(i as isize + r + 1) - one(i as isize - r);
        }
    }
}

/// Stronger colours in a BGRA picture, with the light of each pixel as it was: what Direct2D does as "saturation".
pub fn vivid(px: &mut [u8], by: f32) {
    for p in px.as_chunks_mut::<4>().0 {
        let light = 0.0722 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.2126 * f32::from(p[2]);
        p[..3].iter_mut().for_each(|c| *c = (light + by * (f32::from(*c) - light)).round() as u8);
    }
}

/// The evened light in a BGRA picture.
pub fn even(px: &mut [u8], light: Light) {
    let all: Vec<u8> = (0..=255).map(|v| (light.at(v as f32 / 255.0) * 255.0).round() as u8).collect();
    px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[..3].iter_mut().for_each(|c| *c = all[*c as usize]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_fades_inwards() {
        let all: Vec<_> = lines().collect();
        assert_eq!((all.len(), all[0].0, all[9].0), (10, 10.0, 1.0));
        // What the lines at this depth give together.
        let at = |deep: f32| all.iter().filter(|l| l.0 > deep).fold(0.0, |a, l| a + l.1 * (1.0 - a));
        assert!((at(0.5) - LIGHT).abs() < 1e-5);
        assert!((0..9).all(|i| at(i as f32 + 0.5) > at(i as f32 + 1.5)));
        assert!(at(9.5) < 0.01);
    }

    #[test]
    fn the_grain_is_neither_light_nor_dark() {
        let px = grain();
        assert_eq!(px.len(), (GRAIN * GRAIN * 4) as usize);
        let sum: i64 = px.chunks(4).map(|p| if p[0] > 0 { p[3] as i64 } else { -(p[3] as i64) }).sum();
        assert!(sum.abs() < i64::from(GRAIN * GRAIN / 8), "{sum}");
        assert!(px.chunks(4).all(|p| p[3] <= 40 && (p[0] == 0 || p[0] == p[3])));
    }

    #[test]
    fn a_blur_spreads_and_keeps_the_light() {
        let (w, h) = (60, 40);
        let mut px: Vec<u8> =
            (0..w * h).flat_map(|i| [if i % w < 30 { 0 } else { 200 }, 90, 90, 255]).collect();
        soften(&mut px, (w, h), 6.0);
        let at = |x: usize| px[(20 * w + x) * 4];
        assert!(at(0) == 0 && at(59) == 200 && (85..115).contains(&at(30)));
        assert!((1..60).all(|x| at(x) >= at(x - 1)));
        assert!(px.chunks(4).all(|p| p[1..] == [90, 90, 255]));
    }

    #[test]
    fn the_light_is_evened_and_nothing_else() {
        let mut px = [0, 255, 77, 255];
        even(&mut px, Light::behind(smooth_shapes::color::Color::BLACK));
        assert_eq!((px[0], px[1], px[3]), (0, 179, 255));
        assert!(px[2].abs_diff(77) < 5);
    }

    #[test]
    fn stronger_colours_have_the_same_light() {
        let mut px = [120, 100, 90, 255, 77, 77, 77, 255];
        let light = |p: &[u8]| 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32;
        let before = light(&px);
        vivid(&mut px, 2.5);
        assert!((light(&px) - before).abs() < 1.0 && px[0] > 150 && px[2] < 80);
        assert_eq!(px[4..], [77, 77, 77, 255]);
    }
}
