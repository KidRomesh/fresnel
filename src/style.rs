//! Plasma style: the glass behind panels and pop-ups. Colours come from the
//! live colour scheme, so only the glass amount is baked in.
use crate::ini::write_atomic;
use crate::palette::Mode;
use anyhow::Result;
use std::fmt::Write;
use std::path::Path;

/// Goes up when the drawing changes, so Plasma never shows a cached old one.
const ART: u8 = 9;

pub fn name(mode: Mode, alpha: f32, colours: &[u8]) -> String {
    // A short fingerprint (FNV), enough to tell two palettes apart.
    let mark = colours.iter().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    });
    format!(
        "fresnel-{}-{:.0}-r{ART}-{mark:08x}",
        if mode == Mode::Dark { "dark" } else { "light" },
        alpha * 100.0
    )
}

fn frame(r: f32, alpha: f32, shadow: bool, mode: Mode) -> String {
    const M: f32 = 32.0;
    const P: f32 = 10.0;
    let dark = mode == Mode::Dark;
    let ring = if dark { 0.16 } else { 0.55 };
    let shade = if dark { 0.16 } else { 0.10 };
    let mut o = String::from(
        "<style type=\"text/css\" id=\"current-color-scheme\">.ColorScheme-Background{color:#1b1b22;stop-color:#1b1b22;}</style>\n",
    );
    // x and y of a 3x3 grid of pieces
    let grid = |x0: f32, y0: f32, c: f32| {
        let (a, b) = ([x0, x0 + c, x0 + c + M], [y0, y0 + c, y0 + c + M]);
        let s = [c, M, c];
        [
            "topleft",
            "top",
            "topright",
            "left",
            "center",
            "right",
            "bottomleft",
            "bottom",
            "bottomright",
        ]
        .into_iter()
        .enumerate()
        .map(move |(i, n)| (n, i % 3, i / 3, a[i % 3], b[i / 3], s[i % 3], s[i / 3]))
    };
    // The outline of the piece, rounded on its outer corner; `i` shrinks it.
    let shape = |col: usize, row: usize, x: f32, y: f32, w: f32, h: f32, i: f32| -> String {
        let (l, t) = (
            x + if col == 0 { i } else { 0.0 },
            y + if row == 0 { i } else { 0.0 },
        );
        let (rr, b) = (
            x + w - if col == 2 { i } else { 0.0 },
            y + h - if row == 2 { i } else { 0.0 },
        );
        let k = r - i;
        match (col, row) {
            (0, 0) => format!("M{l} {b}A{k} {k} 0 0 1 {rr} {t}V{b}z"),
            (2, 0) => format!("M{l} {t}A{k} {k} 0 0 1 {rr} {b}H{l}z"),
            (0, 2) => format!("M{l} {t}A{k} {k} 0 0 0 {rr} {b}V{t}z"),
            (2, 2) => format!("M{rr} {t}A{k} {k} 0 0 1 {l} {b}V{t}z"),
            _ => format!("M{l} {t}H{rr}V{b}H{l}z"),
        }
    };
    for (n, c, w, x, y, pw, ph) in grid(0.0, 0.0, r) {
        let outer = shape(c, w, x, y, pw, ph, 0.0);
        let _ = write!(
            o,
            "<g id=\"{n}\"><rect x=\"{x}\" y=\"{y}\" width=\"{pw}\" height=\"{ph}\" fill=\"#000\" fill-opacity=\"0\"/>\
            <path class=\"ColorScheme-Background\" style=\"fill:currentColor;fill-opacity:{alpha:.3}\" d=\"{outer}\"/>"
        );
        if n != "center" {
            let _ = write!(
                o,
                "<path fill=\"#fff\" fill-opacity=\"{ring}\" fill-rule=\"evenodd\" d=\"{outer}{}\"/>",
                shape(c, w, x, y, pw, ph, 1.0)
            );
        }
        o.push_str("</g>\n");
    }
    for (n, c, w, x, y, pw, ph) in grid(100.0, 0.0, r) {
        let _ = writeln!(
            o,
            "<g id=\"mask-{n}\"><rect x=\"{x}\" y=\"{y}\" width=\"{pw}\" height=\"{ph}\" fill=\"#000\" fill-opacity=\"0\"/>\
            <path fill=\"#000\" d=\"{}\"/></g>",
            // KDE blurs in whole steps; a pixel inside, they hide under the rim.
            shape(c, w, x, y, pw, ph, 1.0)
        );
    }
    // Only for pop-ups. Plasma hangs a panel's shadow on its whole window, and
    // for a floating one it sometimes forgets to trim it: a faint box is left
    // between the panel and the edge of the screen.
    if shadow {
        // Shadow ring: starts at the panel's edge and fades out over P pixels.
        let (sx, c) = (200.0, P + r);
        let (x1, x2, y1, y2) = (sx + c, sx + c + M, c, c + M);
        let fall = [
            (0.0, 1.0),
            (0.15, 0.7),
            (0.35, 0.38),
            (0.6, 0.13),
            (0.82, 0.03),
            (1.0, 0.0),
        ];
        let stops = |from: f32| {
            fall.iter().fold(
                format!("<stop offset=\"{from:.4}\" stop-color=\"#000\" stop-opacity=\"0\"/>"),
                |mut s, (d, a)| {
                    let _ = write!(
                        s,
                        "<stop offset=\"{:.4}\" stop-color=\"#000\" stop-opacity=\"{:.4}\"/>",
                        from + d * (1.0 - from),
                        a * shade
                    );
                    s
                },
            )
        };
        let inner = stops(r / c);
        for (id, cx, cy) in [
            ("tl", x1, y1),
            ("tr", x2, y1),
            ("bl", x1, y2),
            ("br", x2, y2),
        ] {
            let _ = writeln!(
                o,
                "<radialGradient id=\"s{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"{cx}\" cy=\"{cy}\" r=\"{c}\">{inner}</radialGradient>"
            );
        }
        for (id, a, b, d, e) in [
            ("t", 0.0, y1, 0.0, 0.0),
            ("b", 0.0, y2, 0.0, y2 + c),
            ("l", x1, 0.0, sx, 0.0),
            ("r", x2, 0.0, x2 + c, 0.0),
        ] {
            let _ = writeln!(
                o,
                "<linearGradient id=\"s{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{a}\" y1=\"{b}\" x2=\"{d}\" y2=\"{e}\">{inner}</linearGradient>"
            );
        }
        for (n, _, _, x, y, pw, ph) in grid(sx, 0.0, c) {
            let g = match n {
                "topleft" => "stl",
                "top" => "st",
                "topright" => "str",
                "left" => "sl",
                "right" => "sr",
                "bottomleft" => "sbl",
                "bottom" => "sb",
                "bottomright" => "sbr",
                _ => "",
            };
            let fill = if g.is_empty() {
                "#000\" fill-opacity=\"0".to_owned()
            } else {
                format!("url(#{g})")
            };
            let _ = writeln!(
                o,
                "<rect id=\"shadow-{n}\" x=\"{x}\" y=\"{y}\" width=\"{pw}\" height=\"{ph}\" fill=\"{fill}\"/>"
            );
        }
    }
    // Sizes KDE reads instead of drawing.
    let mut hint = |id: &str, k: usize, w: f32, h: f32| {
        let _ = writeln!(
            o,
            "<rect id=\"{id}\" x=\"{}\" y=\"160\" width=\"{w}\" height=\"{h}\" fill=\"#000\" fill-opacity=\"0\"/>",
            k as f32 * 24.0
        );
    };
    for (k, side) in ["top", "bottom", "left", "right"].into_iter().enumerate() {
        let tall = k < 2;
        // Pop-ups have round corners, so what is in them keeps clear of the rim.
        let air = if shadow { 10.0 } else { 4.0 };
        hint(&format!("hint-{side}-margin"), k, air, air);
        hint(&format!("thick-hint-{side}-margin"), k + 4, 8.0, 8.0);
        if shadow {
            hint(
                &format!("shadow-hint-{side}-margin"),
                k + 8,
                if tall { 2.0 } else { P },
                if tall { P } else { 2.0 },
            );
        }
    }
    hint("thick-center", 12, 8.0, 8.0);
    hint("hint-stretch-borders", 13, 8.0, 8.0);
    let (w, h) = (460.0, 280.0);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{o}</svg>\n"
    )
}

pub fn write(dir: &Path, name: &str, mode: Mode, alpha: f32) -> Result<()> {
    let panel = frame(14.0, alpha, false, mode);
    // Pop-ups hold text and controls, so their glass stays thicker.
    let popup = frame(16.0, 1.0 - (1.0 - alpha) * 0.5, true, mode);
    for sub in ["", "translucent/"] {
        write_atomic(
            &dir.join(format!("{sub}widgets/panel-background.svg")),
            panel.as_bytes(),
        )?;
        write_atomic(
            &dir.join(format!("{sub}dialogs/background.svg")),
            popup.as_bytes(),
        )?;
    }
    write_atomic(
        &dir.join("plasmarc"),
        b"[AdaptiveTransparency]\nenabled=true\n\n[BlurBehindEffect]\nenabled=true\n",
    )?;
    let meta = serde_json::json!({
        "KPlugin": { "Id": name, "Name": "Fresnel glass", "Description": "Frosted panels and pop-ups",
            "Authors": [{ "Name": "Romi and Mithra" }], "Version": "2.0.0", "License": "MIT", "EnabledByDefault": true },
        "X-Plasma-API": "5.0"
    });
    write_atomic(
        &dir.join("metadata.json"),
        serde_json::to_string_pretty(&meta)?.as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel's shadow stays behind when the panel docks and floats again.
    #[test]
    fn panels_cast_no_shadow() {
        for mode in [Mode::Dark, Mode::Light] {
            assert!(!frame(14.0, 0.6, false, mode).contains("shadow-"));
            assert!(frame(6.0, 0.8, true, mode).contains("shadow-top"));
        }
    }

    #[test]
    fn blur_ends_under_the_rim() {
        let svg = frame(14.0, 0.6, false, Mode::Dark);
        let left = |id: &str| {
            let at = svg.find(&format!("id=\"{id}\"")).unwrap();
            let path = &svg[at..][svg[at..].find(" d=\"M").unwrap() + 5..];
            path.split(' ').next().unwrap().parse::<f32>().unwrap()
        };
        assert_eq!((left("left"), left("mask-left")), (0.0, 101.0));
    }

    #[test]
    fn panels_are_written_without_one() {
        let dir = std::env::temp_dir().join(format!("fresnel-style-{}", std::process::id()));
        write(&dir, "x", Mode::Dark, 0.6).unwrap();
        for f in ["", "translucent/"] {
            let svg = dir.join(format!("{f}widgets/panel-background.svg"));
            assert!(!std::fs::read_to_string(svg).unwrap().contains("shadow-"));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
