//! How frosted glass evens out the light behind it, for what paints it and for what asks whether a text on it can be read.
//!
//! A tint alone has to be nearly solid before white letters can be read on a white wallpaper. So dark glass first takes the glare out of
//! what is behind it, and pale glass lifts what is too dark. All that lies between stays nearly as it is, so the tint can be thin.
//!
//! Invariant: no part of a colour behind the tint is outside of [`Light::ends`], whatever the wallpaper is.
use smooth_shapes::color::Color;

/// How much of the way from black to white is left.
const LEFT: f32 = 0.7;

/// From 0 to 1 it gives `add + much * light ^ power`, for red, green and blue alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub much: f32,
    pub power: f32,
    pub add: f32,
}

impl Light {
    /// Behind a tint of this colour.
    pub fn behind(tint: Color) -> Light {
        if is_dark(tint) {
            Light { much: LEFT, power: 0.7, add: 0.0 }
        } else {
            Light { much: LEFT, power: 1.4, add: 1.0 - LEFT }
        }
    }
    pub fn at(&self, light: f32) -> f32 {
        self.add + self.much * light.powf(self.power)
    }
    /// What black and what white become.
    pub fn ends(&self) -> [f32; 2] {
        [self.at(0.0), self.at(1.0)]
    }
}

/// Whether glass of this colour is for light letters.
pub fn is_dark(tint: Color) -> bool {
    tint.luminance() < 0.4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_glass_takes_the_glare_and_pale_glass_the_gloom() {
        let (dark, pale) = (Light::behind(Color::BLACK), Light::behind(Color::WHITE));
        assert_eq!((dark.ends(), pale.ends()), ([0.0, 0.7], [1.0 - LEFT, 1.0]));
        // What is dark behind dark glass stays about as it is, and what is light behind pale glass.
        assert!((dark.at(0.3) - 0.3).abs() < 0.02 && (pale.at(0.7) - 0.7).abs() < 0.03);
        for l in [dark, pale] {
            assert!((0..100).all(|i| l.at(i as f32 / 100.0) < l.at((i + 1) as f32 / 100.0)));
        }
    }
}
