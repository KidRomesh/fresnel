//! OKLCH colour maths. Lightness here matches what eyes see, so palettes from
//! any wallpaper end up equally readable.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// Lightness 0..1, chroma 0..~0.37, hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

fn to_linear(v: u8) -> f32 {
    let v = v as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

impl Rgb {
    pub fn lch(self) -> Lch {
        let (r, g, b) = (to_linear(self.0), to_linear(self.1), to_linear(self.2));
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let bb = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Lch {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            c: a.hypot(bb),
            h: bb.atan2(a).to_degrees().rem_euclid(360.0),
        }
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// `r,g,b`, the way KDE writes colours.
    pub fn kde(self) -> String {
        format!("{},{},{}", self.0, self.1, self.2)
    }

    fn luminance(self) -> f32 {
        0.2126 * to_linear(self.0) + 0.7152 * to_linear(self.1) + 0.0722 * to_linear(self.2)
    }
}

pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (x, y) = (a.luminance(), b.luminance());
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

impl Lch {
    pub fn new(l: f32, c: f32, h: f32) -> Self {
        Lch {
            l,
            c,
            h: h.rem_euclid(360.0),
        }
    }

    fn linear(self) -> [f32; 3] {
        let (a, b) = (
            self.c * self.h.to_radians().cos(),
            self.c * self.h.to_radians().sin(),
        );
        let l = (self.l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (self.l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (self.l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }

    /// Convert to sRGB, easing off the saturation if the screen can't show it.
    pub fn rgb(self) -> Rgb {
        let mut c = self;
        for _ in 0..40 {
            if c.linear().iter().all(|v| (-0.001..=1.001).contains(v)) {
                break;
            }
            c.c *= 0.93;
        }
        let [r, g, b] = c
            .linear()
            .map(|v| (from_linear(v.clamp(0.0, 1.0)) * 255.0).round() as u8);
        Rgb(r, g, b)
    }

    /// Shift lightness until the colour reads clearly on every background.
    pub fn readable_on(self, backgrounds: &[Rgb], ratio: f32) -> Rgb {
        let bg = backgrounds.iter().map(|b| b.lch().l).sum::<f32>() / backgrounds.len() as f32;
        let step = if bg < 0.6 { 0.01 } else { -0.01 };
        let mut c = self;
        while (0.0..=1.0).contains(&c.l) {
            let out = c.rgb();
            if backgrounds.iter().all(|&b| contrast(out, b) >= ratio) {
                return out;
            }
            c.l += step;
        }
        if step > 0.0 {
            Rgb(255, 255, 255)
        } else {
            Rgb(0, 0, 0)
        }
    }
}
