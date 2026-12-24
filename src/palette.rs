//! Wallpaper in, theme colours out.
use crate::color::{Lch, Rgb, contrast};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
}

/// The two colours that define a wallpaper.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Seed {
    pub hue: f32,
    pub chroma: f32,
    pub second_hue: f32,
}

#[derive(Clone, Debug)]
pub struct Palette {
    pub mode: Mode,
    pub window: Rgb,
    pub window_alt: Rgb,
    pub view: Rgb,
    pub view_alt: Rgb,
    pub button: Rgb,
    pub button_alt: Rgb,
    pub header: Rgb,
    pub header_inactive: Rgb,
    pub tooltip: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    pub accent: Rgb,
    pub on_accent: Rgb,
    pub visited: Rgb,
    pub selection: Rgb,
    pub on_selection: Rgb,
    pub negative: Rgb,
    pub neutral: Rgb,
    pub positive: Rgb,
}

/// Plasma's bundled wallpapers are folders with one image per resolution.
pub fn resolve_image(path: &Path, mode: Mode) -> Result<PathBuf> {
    if path.is_file() {
        return Ok(path.to_owned());
    }
    let dirs: &[&str] = match mode {
        Mode::Dark => &["contents/images_dark", "contents/images"],
        Mode::Light => &["contents/images"],
    };
    for d in dirs {
        let mut files: Vec<_> = std::fs::read_dir(path.join(d))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|e| {
                    ["png", "jpg", "jpeg", "webp"]
                        .iter()
                        .any(|x| e.eq_ignore_ascii_case(x))
                })
            })
            .collect();
        files.sort();
        if let Some(f) = files.pop() {
            return Ok(f);
        }
    }
    anyhow::bail!("no image found at {}", path.display())
}

pub fn seed_from_file(path: &Path) -> Result<Seed> {
    let img = image::ImageReader::open(path)
        .with_context(|| format!("opening {}", path.display()))?
        .with_guessed_format()?
        .decode()
        .with_context(|| {
            format!(
                "{} is not a picture I can read (jpg, png, webp, bmp, gif)",
                path.display()
            )
        })?;
    Ok(seed_from_image(&img))
}

pub fn seed_from_image(img: &image::DynamicImage) -> Seed {
    let small = img.thumbnail(160, 160).to_rgb8();
    seed(small.pixels().map(|p| Rgb(p[0], p[1], p[2])))
}

const BINS: usize = 36;

fn circ(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

pub fn seed(pixels: impl Iterator<Item = Rgb>) -> Seed {
    let mut all = 0usize;
    let mut colourful = Vec::new();
    for p in pixels {
        all += 1;
        let c = p.lch();
        // Near-black, near-white and grey pixels have no meaningful hue.
        if (0.15..0.97).contains(&c.l) && c.c > 0.035 {
            // Prefer vivid mid-tones: a small neon sign beats a big dull wall.
            let mid = 1.0 - ((c.l - 0.62).abs() / 0.62).min(1.0) * 0.6;
            colourful.push((c, c.c.powf(1.3) * mid));
        }
    }
    if colourful.is_empty() || (colourful.len() as f32) < all as f32 * 0.01 {
        return Seed {
            hue: 275.0,
            chroma: 0.02,
            second_hue: 275.0,
        };
    }
    let mut hist = [0f32; BINS];
    for (c, w) in &colourful {
        hist[(c.h / 10.0) as usize % BINS] += w;
    }
    let smooth: Vec<f32> = (0..BINS)
        .map(|i| hist[(i + BINS - 1) % BINS] * 0.5 + hist[i] + hist[(i + 1) % BINS] * 0.5)
        .collect();
    let centre = |i: usize| i as f32 * 10.0 + 5.0;
    let best = (0..BINS)
        .max_by(|&a, &b| smooth[a].total_cmp(&smooth[b]))
        .unwrap();

    let (mut x, mut y, mut cw, mut w) = (0f32, 0f32, 0f32, 0f32);
    for (c, k) in &colourful {
        if circ(c.h, centre(best)) <= 20.0 {
            x += c.h.to_radians().cos() * k;
            y += c.h.to_radians().sin() * k;
            cw += c.c * k;
            w += k;
        }
    }
    let hue = y.atan2(x).to_degrees().rem_euclid(360.0);
    let second = (0..BINS)
        .filter(|&i| circ(centre(i), hue) > 50.0 && smooth[i] > smooth[best] * 0.08)
        .max_by(|&a, &b| smooth[a].total_cmp(&smooth[b]))
        .map_or(hue + 60.0, centre);
    Seed {
        hue,
        chroma: cw / w,
        second_hue: second.rem_euclid(360.0),
    }
}

impl Palette {
    pub fn new(seed: Seed, mode: Mode) -> Self {
        let h = seed.hue;
        let grey = seed.chroma < 0.03;
        let tint = if grey {
            0.006
        } else {
            (seed.chroma * 0.22).clamp(0.012, 0.03)
        };
        let vivid = if grey {
            0.035
        } else {
            seed.chroma.clamp(0.08, 0.14)
        };
        let dark = mode == Mode::Dark;
        let s = |d: f32, l: f32| {
            Lch::new(
                if dark { d } else { l },
                if dark { tint } else { tint * 0.5 },
                h,
            )
            .rgb()
        };

        let window = s(0.205, 0.955);
        let window_alt = s(0.235, 0.93);
        let view = s(0.17, 0.99);
        let view_alt = s(0.19, 0.97);
        let button = s(0.27, 0.92);
        let button_alt = s(0.33, 0.87);
        let header = s(0.185, 0.925);
        let header_inactive = s(0.205, 0.95);
        let tooltip = s(0.25, 0.98);
        let surfaces = [window, window_alt, view, view_alt, button, header, tooltip];

        let ink = |l_dark: f32, l_light: f32, c: f32, hue: f32| {
            Lch::new(if dark { l_dark } else { l_light }, c, hue)
        };
        let text = ink(0.94, 0.24, tint * 0.6, h).readable_on(&surfaces, 9.0);
        let text_dim = ink(0.72, 0.48, tint, h).readable_on(&surfaces, 4.5);
        let accent = ink(0.80, 0.50, vivid, h).readable_on(&surfaces, 4.5);
        let visited = ink(0.78, 0.48, vivid * 0.85, seed.second_hue).readable_on(&surfaces, 4.5);
        let negative = ink(0.74, 0.52, 0.15, 22.0).readable_on(&surfaces, 4.5);
        let neutral = ink(0.82, 0.52, 0.12, 80.0).readable_on(&surfaces, 4.5);
        let positive = ink(0.80, 0.50, 0.13, 152.0).readable_on(&surfaces, 4.5);

        let selection = Lch::new(
            if dark { 0.45 } else { 0.86 },
            vivid * if dark { 0.85 } else { 0.5 },
            h,
        )
        .rgb();
        let on_selection = ink(0.97, 0.22, tint * 0.5, h).readable_on(&[selection], 5.5);
        let on_accent = [Lch::new(0.18, tint, h).rgb(), Lch::new(0.99, 0.0, h).rgb()]
            .into_iter()
            .max_by(|&a, &b| contrast(a, accent).total_cmp(&contrast(b, accent)))
            .unwrap();

        Palette {
            mode,
            window,
            window_alt,
            view,
            view_alt,
            button,
            button_alt,
            header,
            header_inactive,
            tooltip,
            text,
            text_dim,
            accent,
            on_accent,
            visited,
            selection,
            on_selection,
            negative,
            neutral,
            positive,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hue_is_readable() {
        for mode in [Mode::Dark, Mode::Light] {
            for hue in (0..360).step_by(5) {
                for chroma in [0.02, 0.06, 0.15, 0.3] {
                    let p = Palette::new(
                        Seed {
                            hue: hue as f32,
                            chroma,
                            second_hue: hue as f32 + 90.0,
                        },
                        mode,
                    );
                    for bg in [
                        p.window,
                        p.window_alt,
                        p.view,
                        p.view_alt,
                        p.button,
                        p.header,
                        p.header_inactive,
                        p.tooltip,
                    ] {
                        assert!(contrast(p.text, bg) >= 7.0, "text {mode:?} {hue} {chroma}");
                        for fg in [
                            p.text_dim, p.accent, p.visited, p.negative, p.neutral, p.positive,
                        ] {
                            assert!(contrast(fg, bg) >= 4.3, "ink {mode:?} {hue} {chroma}");
                        }
                    }
                    assert!(contrast(p.on_selection, p.selection) >= 5.5);
                    assert!(contrast(p.on_accent, p.accent) >= 4.5);
                }
            }
        }
    }

    #[test]
    fn small_vivid_beats_big_dull() {
        let dull = std::iter::repeat_n(Rgb(70, 76, 84), 9000);
        let neon = std::iter::repeat_n(Rgb(255, 60, 150), 400);
        let s = seed(dull.chain(neon));
        assert!(circ(s.hue, Rgb(255, 60, 150).lch().h) < 10.0, "{s:?}");
    }

    #[test]
    fn grey_wallpaper_stays_grey() {
        assert!(seed(std::iter::repeat_n(Rgb(90, 90, 90), 500)).chroma < 0.03);
    }
}
