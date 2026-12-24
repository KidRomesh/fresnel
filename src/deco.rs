//! Draws the window frame: a frosted title bar, soft shadow and round buttons,
//! as an Aurorae theme (SVG files that KWin already knows how to use).
use crate::color::Rgb;
use crate::ini::write_atomic;
use crate::palette::{Mode, Palette};
use anyhow::Result;
use std::fmt::Write;
use std::path::Path;

const SHADOW: f32 = 48.0;
const RADIUS: f32 = 13.0;
const TITLE: f32 = 36.0;
const MID: f32 = 32.0;
const FOOT: f32 = 4.0;

/// (distance from the window 0..1, share of the shadow's strength)
const FALLOFF: [(f32, f32); 7] = [
    (0.0, 1.0),
    (0.12, 0.74),
    (0.26, 0.47),
    (0.42, 0.26),
    (0.6, 0.11),
    (0.8, 0.03),
    (1.0, 0.0),
];

fn svg(w: f32, h: f32, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" \
         width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n{body}</svg>\n"
    )
}

fn stops(strength: f32, map: impl Fn(f32) -> f32) -> String {
    let mut v: Vec<(f32, f32)> = FALLOFF
        .iter()
        .map(|&(d, a)| (map(d), a * strength))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.iter().fold(String::new(), |mut s, (o, a)| {
        let _ = write!(
            s,
            "<stop offset=\"{o:.4}\" stop-color=\"#000\" stop-opacity=\"{a:.4}\"/>"
        );
        s
    })
}

struct Frame {
    prefix: &'static str,
    /// Space around the window.
    pad: f32,
    fill: String,
    fill_alpha: f32,
    /// Shadow strength; 0 draws no shadow.
    shadow: f32,
    /// Bright line along the top edge, as if light catches the glass.
    rim: Option<(String, f32)>,
    y: f32,
}

/// Nine pieces (corners, edges, centre) that KWin stretches to fit a window.
fn nine_patch(o: &mut String, f: &Frame) {
    let (n, p, r) = (f.prefix, f.pad, RADIUS);
    let (left, top) = (p + r, p + TITLE);
    let (x1, x2) = (left, left + MID);
    let w = x2 + left;
    let (y0, y1, y2) = (f.y, f.y + top, f.y + top + MID);
    let bottom = FOOT + p;
    let (wx, wr, wy, wb) = (p, w - p, y0 + p, y2 + FOOT);

    if f.shadow > 0.0 {
        let lin = |id: &str, a: [f32; 4]| {
            format!(
                "<linearGradient id=\"{n}-g{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{}</linearGradient>\n",
                a[0],
                a[1],
                a[2],
                a[3],
                stops(f.shadow, |d| d)
            )
        };
        let rad = |id: &str, cx: f32, cy: f32, inner: f32| {
            let big = inner + p;
            let s = stops(f.shadow, |d| (inner + d * p) / big);
            format!(
                "<radialGradient id=\"{n}-g{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"{cx}\" cy=\"{cy}\" r=\"{big}\">{s}</radialGradient>\n"
            )
        };
        o.push_str("<defs>\n");
        o.push_str(&lin("l", [wx, 0.0, 0.0, 0.0]));
        o.push_str(&lin("r", [wr, 0.0, w, 0.0]));
        o.push_str(&lin("t", [0.0, wy, 0.0, y0]));
        o.push_str(&lin("b", [0.0, wb, 0.0, wb + p]));
        o.push_str(&rad("tl", wx + r, wy + r, r));
        o.push_str(&rad("tr", wr - r, wy + r, r));
        o.push_str(&rad("bl", wx, wb, 0.0));
        o.push_str(&rad("br", wr, wb, 0.0));
        o.push_str("</defs>\n");
    }
    let shade = |g: &str, d: String| {
        if f.shadow > 0.0 {
            format!("<path d=\"{d}\" fill=\"url(#{n}-g{g})\"/>")
        } else {
            String::new()
        }
    };
    let rect = |x: f32, y: f32, w: f32, h: f32| format!("M{x} {y}h{w}v{h}h{}z", -w);
    let body = |d: String| {
        format!(
            "<path d=\"{d}\" fill=\"{}\" fill-opacity=\"{:.3}\"/>",
            f.fill, f.fill_alpha
        )
    };
    let mut piece = |id: &str, x: f32, y: f32, w: f32, h: f32, inner: String| {
        // The invisible box pins each piece to its exact size.
        let _ = writeln!(
            o,
            "<g id=\"{n}-{id}\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" fill=\"#000\" fill-opacity=\"0\"/>{inner}</g>"
        );
    };
    let rim = |d: String| {
        f.rim.as_ref().map_or(String::new(), |(c, a)| {
            format!("<path d=\"{d}\" fill=\"{c}\" fill-opacity=\"{a:.3}\"/>")
        })
    };

    // Top corners: round shadow, straight shadow below it, then the glass.
    let (ay, ri) = (wy + r, r - 1.0);
    piece(
        "topleft",
        0.0,
        y0,
        left,
        top,
        shade(
            "tl",
            format!("M0 {y0}h{left}v{p}A{r} {r} 0 0 0 {wx} {ay}H0z"),
        ) + &shade("l", rect(0.0, ay, p, y1 - ay))
            + &body(format!("M{wx} {y1}V{ay}A{r} {r} 0 0 1 {x1} {wy}V{y1}z"))
            + &rim(format!(
                "M{wx} {ay}A{r} {r} 0 0 1 {x1} {wy}v1A{ri} {ri} 0 0 0 {} {ay}z",
                wx + 1.0
            )),
    );
    piece(
        "topright",
        x2,
        y0,
        left,
        top,
        shade(
            "tr",
            format!("M{w} {y0}h{}v{p}A{r} {r} 0 0 1 {wr} {ay}H{w}z", -left),
        ) + &shade("r", rect(wr, ay, p, y1 - ay))
            + &body(format!("M{wr} {y1}V{ay}A{r} {r} 0 0 0 {x2} {wy}V{y1}z"))
            + &rim(format!(
                "M{wr} {ay}A{r} {r} 0 0 0 {x2} {wy}v1A{ri} {ri} 0 0 1 {} {ay}z",
                wr - 1.0
            )),
    );
    piece(
        "top",
        x1,
        y0,
        MID,
        top,
        shade("t", rect(x1, y0, MID, p))
            + &body(rect(x1, wy, MID, TITLE))
            + &rim(rect(x1, wy, MID, 1.0)),
    );
    piece(
        "left",
        0.0,
        y1,
        left,
        MID,
        shade("l", rect(0.0, y1, p, MID)) + &body(rect(wx, y1, r, MID)),
    );
    piece(
        "right",
        x2,
        y1,
        left,
        MID,
        shade("r", rect(wr, y1, p, MID)) + &body(rect(x2, y1, r, MID)),
    );
    piece("center", x1, y1, MID, MID, body(rect(x1, y1, MID, MID)));
    piece(
        "bottomleft",
        0.0,
        y2,
        left,
        bottom,
        shade("l", rect(0.0, y2, p, FOOT))
            + &shade("bl", rect(0.0, wb, p, p))
            + &shade("b", rect(wx, wb, r, p))
            + &body(rect(wx, y2, r, FOOT)),
    );
    piece(
        "bottomright",
        x2,
        y2,
        left,
        bottom,
        shade("r", rect(wr, y2, p, FOOT))
            + &shade("br", rect(wr, wb, p, p))
            + &shade("b", rect(x2, wb, r, p))
            + &body(rect(x2, y2, r, FOOT)),
    );
    piece(
        "bottom",
        x1,
        y2,
        MID,
        bottom,
        shade("b", rect(x1, wb, MID, p)) + &body(rect(x1, y2, MID, FOOT)),
    );
}

fn decoration(p: &Palette, glass: u8) -> String {
    let dark = p.mode == Mode::Dark;
    // glass 0 = solid title bar, 100 = barely there.
    let alpha = 1.0 - f32::from(glass.min(100)) / 100.0 * 0.85;
    let rim = |a: f32| Some(("#ffffff".to_owned(), if dark { a } else { 0.8 }));
    let mut o = String::from(
        "<rect id=\"hint-stretch-borders\" x=\"0\" y=\"-9\" width=\"4\" height=\"4\"/>\n",
    );
    let step = SHADOW * 2.0 + TITLE + MID + FOOT + 10.0;
    nine_patch(
        &mut o,
        &Frame {
            prefix: "decoration",
            pad: SHADOW,
            fill: p.header.hex(),
            fill_alpha: alpha,
            shadow: if dark { 0.28 } else { 0.18 },
            rim: rim(0.22),
            y: 0.0,
        },
    );
    nine_patch(
        &mut o,
        &Frame {
            prefix: "decoration-inactive",
            pad: SHADOW,
            fill: p.header_inactive.hex(),
            fill_alpha: alpha,
            shadow: if dark { 0.15 } else { 0.10 },
            rim: rim(0.10),
            y: step,
        },
    );
    // KWin measures the blur area one pixel inside the shadow.
    nine_patch(
        &mut o,
        &Frame {
            prefix: "mask",
            pad: SHADOW - 1.0,
            fill: "#000000".into(),
            fill_alpha: 1.0,
            shadow: 0.0,
            rim: None,
            y: step * 2.0,
        },
    );
    for (i, (id, c)) in [
        ("decoration-maximized", p.header),
        ("decoration-maximized-inactive", p.header_inactive),
    ]
    .iter()
    .enumerate()
    {
        let _ = writeln!(
            o,
            "<rect id=\"{id}-center\" x=\"{}\" y=\"{}\" width=\"32\" height=\"32\" fill=\"{}\" fill-opacity=\"{alpha:.3}\"/>",
            i * 40,
            step * 3.0,
            c.hex()
        );
    }
    svg(SHADOW * 2.0 + RADIUS * 2.0 + MID, step * 3.0 + 40.0, &o)
}

/// One button: every state side by side in a 24px box.
fn button(p: &Palette, glyph: &str, hover: Rgb, on_hover: Rgb) -> String {
    let (t, d) = (p.text.hex(), p.text_dim.hex());
    let (h, oh) = (hover.hex(), on_hover.hex());
    // (state, disc colour, disc opacity, ring opacity, glyph colour, glyph opacity)
    let states: [(&str, &str, f32, f32, &str, f32); 6] = [
        ("active", &t, 0.0, 0.0, &t, 0.95),
        ("inactive", &t, 0.0, 0.0, &d, 0.80),
        ("hover", &h, 1.0, 0.0, &oh, 1.0),
        ("pressed", &h, 0.72, 0.0, &oh, 1.0),
        ("deactivated", &t, 0.0, 0.0, &d, 0.35),
        ("deactivated-inactive", &t, 0.0, 0.0, &d, 0.35),
    ];
    let mut o = String::new();
    for (i, (id, disc, da, ra, ink, ia)) in states.iter().enumerate() {
        let x = i as f32 * 30.0;
        let _ = writeln!(
            o,
            "<g id=\"{id}-center\"><rect x=\"{x}\" y=\"0\" width=\"24\" height=\"24\" fill=\"#000\" fill-opacity=\"0\"/>\
             <circle cx=\"{}\" cy=\"12\" r=\"10.5\" fill=\"{disc}\" fill-opacity=\"{da}\" stroke=\"{t}\" stroke-opacity=\"{ra}\" stroke-width=\"1\"/>\
             <g transform=\"translate({x} 0)\" fill=\"none\" stroke=\"{ink}\" stroke-opacity=\"{ia}\" stroke-width=\"1.6\" \
             stroke-linecap=\"round\" stroke-linejoin=\"round\">{glyph}</g></g>",
            x + 12.0
        );
    }
    svg(180.0, 24.0, &o)
}

pub fn write_theme(dir: &Path, name: &str, p: &Palette, glass: u8) -> Result<()> {
    let put = |f: &str, s: String| write_atomic(&dir.join(f), s.as_bytes());
    put("decoration.svg", decoration(p, glass))?;

    let on_red = p.window.lch().l;
    let red_ink = if on_red < 0.6 {
        p.view
    } else {
        Rgb(255, 255, 255)
    };
    put(
        "close.svg",
        button(
            p,
            "<path d=\"M8.4 8.4l7.2 7.2M15.6 8.4l-7.2 7.2\"/>",
            p.negative,
            red_ink,
        ),
    )?;
    for (file, glyph) in [
        ("minimize", "<path d=\"M7.8 12h8.4\"/>"),
        (
            "maximize",
            "<path d=\"M10 8h4a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-4a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2z\"/>",
        ),
        (
            "restore",
            "<path d=\"M9.2 10.2h3.6a1.4 1.4 0 0 1 1.4 1.4v3.2a1.4 1.4 0 0 1 -1.4 1.4h-3.6a1.4 1.4 0 0 1 -1.4 -1.4v-3.2a1.4 1.4 0 0 1 1.4 -1.4z\"/><path d=\"M10.8 7.8h3.4a2 2 0 0 1 2 2v3.4\"/>",
        ),
        ("keepabove", "<path d=\"M8 13.6l4 -4l4 4\"/>"),
        ("keepbelow", "<path d=\"M8 10.4l4 4l4 -4\"/>"),
        (
            "alldesktops",
            "<path d=\"M12 10.2a1.8 1.8 0 0 1 0 3.6a1.8 1.8 0 0 1 0 -3.6z\"/>",
        ),
        ("shade", "<path d=\"M8 8.6h8M9 14.6l3 -3l3 3\"/>"),
        (
            "help",
            "<path d=\"M9.8 9.8a2.2 2.2 0 1 1 3.2 2c-0.7 0.4 -1 0.7 -1 1.4M12 15.9v0.1\"/>",
        ),
    ] {
        put(
            &format!("{file}.svg"),
            button(p, glyph, p.accent, p.on_accent),
        )?;
    }

    put(
        &format!("{name}rc"),
        format!(
            "[General]\nActiveTextColor={},255\nInactiveTextColor={},255\nTitleAlignment=Center\n\
         TitleVerticalAlignment=Center\nUseTextShadow=false\nShadow=true\nAnimation=120\n\n\
         [Layout]\nBorderLeft=0\nBorderRight=0\nBorderBottom=0\n\
         TitleEdgeTop=6\nTitleEdgeBottom=6\nTitleEdgeLeft=9\nTitleEdgeRight=9\n\
         TitleEdgeTopMaximized=4\nTitleEdgeBottomMaximized=4\nTitleEdgeLeftMaximized=9\nTitleEdgeRightMaximized=9\n\
         TitleBorderLeft=10\nTitleBorderRight=10\nTitleHeight=24\n\
         ButtonWidth=24\nButtonHeight=24\nButtonSpacing=6\nButtonMarginTop=0\nButtonMarginTopMaximized=0\nExplicitButtonSpacer=8\n\
         PaddingLeft={SHADOW}\nPaddingRight={SHADOW}\nPaddingTop={SHADOW}\nPaddingBottom={SHADOW}\n",
            p.text.kde(),
            p.text_dim.kde()
        ),
    )?;
    // KWin's list of themes skips folders without this exact file.
    put(
        "metadata.desktop",
        format!(
            "[Desktop Entry]\nName={name}\nComment=Glass title bars that follow the wallpaper\n\
         X-KDE-PluginInfo-Author=Romi and Mithra\nX-KDE-PluginInfo-Name={name}\nX-KDE-PluginInfo-Version=0.5.2\n"
        ),
    )
}
