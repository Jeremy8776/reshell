//! The shadow and the outline of letters, worked out from the letters themselves. A mask has one byte for each pixel,
//! row by row: how much of the pixel is covered. Pure numbers, so nothing here knows of Windows.

#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Mask {
    /// Everything that is no further than this from what is covered, with a smooth edge.
    pub fn grown(&self, by: f32) -> Mask {
        // How far each pixel is from the edge, squared. One that is half covered lies on it.
        let far = |a: &u8| match a {
            0 => 1e12,
            255 => 0.0,
            a => (0.5 - f32::from(*a) / 255.0).max(0.0).powi(2),
        };
        let mut d: Vec<f32> = self.px.iter().map(far).collect();
        let mut way = Way::new(self.w.max(self.h));
        for x in 0..self.w {
            way.nearest(&mut d, x, self.w, self.h);
        }
        for y in 0..self.h {
            way.nearest(&mut d, y * self.w, 1, self.w);
        }
        let share = |d: f32| ((by + 0.5 - d.sqrt()).clamp(0.0, 1.0) * 255.0).round() as u8;
        let px = d.iter().zip(&self.px).map(|(d, a)| share(*d).max(*a)).collect();
        Mask { px, ..*self }
    }

    /// As soft as a blur of this radius in a browser: three boxes in a row, which nobody can tell from the real curve.
    pub fn blurred(&self, radius: f32) -> Mask {
        let sigma = radius / 2.0;
        if sigma < 0.2 {
            return self.clone();
        }
        let mut a: Vec<f32> = self.px.iter().map(|p| f32::from(*p)).collect();
        let mut line = vec![0.0; self.w.max(self.h)];
        for half in halves(sigma) {
            for y in 0..self.h {
                even(&mut a, &mut line, (y * self.w, 1, self.w), half);
            }
            for x in 0..self.w {
                even(&mut a, &mut line, (x, self.w, self.h), half);
            }
        }
        Mask { px: a.iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect(), ..*self }
    }

    /// In this colour, as premultiplied BGRA.
    pub fn stained(&self, c: smooth_shapes::color::Color) -> Vec<u8> {
        let one = |a: &u8| {
            let a = f32::from(*a) * c.a;
            [c.b * a, c.g * a, c.r * a, a].map(|v| v.round().clamp(0.0, 255.0) as u8)
        };
        self.px.iter().flat_map(one).collect()
    }
}

/// How far each of the three boxes reaches to either side. Each is an odd number of pixels wide.
fn halves(sigma: f32) -> [usize; 3] {
    let ideal = (4.0 * sigma * sigma + 1.0).sqrt();
    let small = {
        let w = ideal.floor() as i32;
        (if w % 2 == 0 { w - 1 } else { w }).max(1)
    };
    let s = small as f32;
    let few = ((12.0 * sigma * sigma - 3.0 * s * s - 12.0 * s - 9.0) / (-4.0 * s - 4.0)).round();
    [0, 1, 2].map(|i| (if (i as f32) < few { small } else { small + 2 }) as usize / 2)
}

/// One row or column, from `at` on, with the next pixel `step` further: each becomes the mean of those around it. Past
/// the ends there is nothing.
fn even(a: &mut [f32], line: &mut [f32], (at, step, count): (usize, usize, usize), half: usize) {
    if half == 0 {
        return;
    }
    let line = &mut line[..count];
    line.iter_mut().enumerate().for_each(|(i, l)| *l = a[at + i * step]);
    let wide = (2 * half + 1) as f32;
    let mut sum: f32 = line.iter().take(half).sum();
    for i in 0..count {
        sum += line.get(i + half).unwrap_or(&0.0);
        if i > half {
            sum -= line[i - half - 1];
        }
        a[at + i * step] = sum / wide;
    }
}

/// Distances along one row or column, after Felzenszwalb and Huttenlocher: the lowest of many parabolas.
struct Way {
    from: Vec<f32>,
    /// Which parabolas are the lowest somewhere, and from where on.
    lowest: Vec<usize>,
    begins: Vec<f32>,
}

impl Way {
    fn new(most: usize) -> Way {
        Way { from: vec![0.0; most], lowest: vec![0; most], begins: vec![0.0; most + 1] }
    }

    fn nearest(&mut self, d: &mut [f32], at: usize, step: usize, count: usize) {
        for i in 0..count {
            self.from[i] = d[at + i * step];
        }
        let f = &self.from;
        let height = |q: usize| f[q] + (q * q) as f32;
        let mut k = 0;
        (self.lowest[0], self.begins[0], self.begins[1]) = (0, f32::MIN, f32::MAX);
        for q in 1..count {
            let meet = |r: usize| (height(q) - height(r)) / (2 * (q - r)) as f32;
            let mut s = meet(self.lowest[k]);
            while s <= self.begins[k] && k > 0 {
                k -= 1;
                s = meet(self.lowest[k]);
            }
            k += 1;
            (self.lowest[k], self.begins[k], self.begins[k + 1]) = (q, s, f32::MAX);
        }
        k = 0;
        for q in 0..count {
            while self.begins[k + 1] < q as f32 {
                k += 1;
            }
            let r = self.lowest[k];
            d[at + q * step] = f[r] + (q.abs_diff(r) * q.abs_diff(r)) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_shapes::color::Color;

    /// One covered pixel in the middle.
    fn dot(side: usize) -> Mask {
        let mut px = vec![0; side * side];
        px[side * side / 2] = 255;
        Mask { w: side, h: side, px }
    }

    #[test]
    fn an_outline_is_round_and_as_thick_as_it_says() {
        let m = dot(21).grown(5.0);
        let at = |x: usize, y: usize| m.px[y * 21 + x];
        assert_eq!((at(10, 10), at(14, 10), at(10, 6)), (255, 255, 255));
        // The edge itself is half covered, and one further there is nothing.
        assert_eq!((at(15, 10), at(16, 10)), (128, 0));
        assert_eq!((at(13, 13), at(14, 14)), (255, 0), "4.2 and 5.7 away");
        let empty = Mask { w: 3, h: 2, px: vec![0; 6] };
        assert_eq!(empty.grown(8.0), empty);
    }

    #[test]
    fn a_soft_shadow_keeps_its_weight_and_its_middle() {
        let m = Mask { w: 41, h: 41, px: vec![0; 41 * 41] };
        let mut box_ = m.clone();
        (16..25).for_each(|y| (16..25).for_each(|x| box_.px[y * 41 + x] = 255));
        let soft = box_.blurred(8.0);
        let sum = |m: &Mask| m.px.iter().map(|p| f32::from(*p)).sum::<f32>();
        assert!((sum(&soft) / sum(&box_) - 1.0).abs() < 0.03, "{} {}", sum(&soft), sum(&box_));
        let row: Vec<u8> = soft.px[20 * 41..21 * 41].to_vec();
        assert!(row[20] < 255 && row[20] > row[25] && row[25] > row[28] && row[0] == 0, "{row:?}");
        assert!((0..41).all(|i| row[i].abs_diff(row[40 - i]) <= 1), "{row:?}");
        assert_eq!(box_.blurred(0.0), box_);
        // It ends within one and a half times the radius, which is the room that it gets.
        assert_eq!(row[24 + 13], 0, "{row:?}");
    }

    #[test]
    fn a_mask_takes_a_colour() {
        let m = Mask { w: 2, h: 1, px: vec![255, 128] };
        let red = Color { r: 1.0, g: 0.0, b: 0.0, a: 0.5 };
        assert_eq!(m.stained(red), [0, 0, 128, 128, 0, 0, 64, 64]);
    }
}
