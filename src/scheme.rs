//! Writes a KDE colour scheme (`.colors`) from a palette.
use crate::color::Rgb;
use crate::palette::Palette;
use std::fmt::Write;

fn set(out: &mut String, p: &Palette, group: &str, bg: Rgb, alt: Rgb, fg: Rgb, dim: Rgb) {
    let _ = writeln!(out, "[{group}]");
    let on_colour = group == "Colors:Selection";
    let pick = |c: Rgb| if on_colour { fg } else { c };
    for (k, v) in [
        ("BackgroundNormal", bg),
        ("BackgroundAlternate", alt),
        ("ForegroundNormal", fg),
        ("ForegroundInactive", dim),
        ("ForegroundActive", pick(p.accent)),
        ("ForegroundLink", pick(p.accent)),
        ("ForegroundVisited", pick(p.visited)),
        ("ForegroundNegative", pick(p.negative)),
        ("ForegroundNeutral", pick(p.neutral)),
        ("ForegroundPositive", pick(p.positive)),
        ("DecorationFocus", p.accent),
        ("DecorationHover", p.accent),
    ] {
        let _ = writeln!(out, "{k}={}", v.kde());
    }
    out.push('\n');
}

/// `dark` colours the parts of Plasma that stay dark in every theme.
pub fn colors_file(p: &Palette, dark: &Palette, name: &str) -> String {
    let mut o = format!("[General]\nColorScheme={name}\nName={name}\n\n[KDE]\ncontrast=4\n\n");
    set(
        &mut o,
        p,
        "Colors:Window",
        p.window,
        p.window_alt,
        p.text,
        p.text_dim,
    );
    set(
        &mut o,
        p,
        "Colors:View",
        p.view,
        p.view_alt,
        p.text,
        p.text_dim,
    );
    set(
        &mut o,
        p,
        "Colors:Button",
        p.button,
        p.button_alt,
        p.text,
        p.text_dim,
    );
    set(
        &mut o,
        p,
        "Colors:Header",
        p.header,
        p.window_alt,
        p.text,
        p.text_dim,
    );
    set(
        &mut o,
        p,
        "Colors:Header][Inactive",
        p.header_inactive,
        p.window_alt,
        p.text_dim,
        p.text_dim,
    );
    set(
        &mut o,
        p,
        "Colors:Tooltip",
        p.tooltip,
        p.window_alt,
        p.text,
        p.text_dim,
    );
    set(
        &mut o,
        dark,
        "Colors:Complementary",
        dark.window,
        dark.window_alt,
        dark.text,
        dark.text_dim,
    );
    set(
        &mut o,
        p,
        "Colors:Selection",
        p.selection,
        p.selection,
        p.on_selection,
        p.on_selection,
    );
    let _ = write!(
        o,
        "[WM]\nactiveBackground={h}\nactiveForeground={t}\nactiveBlend={h}\n\
         inactiveBackground={hi}\ninactiveForeground={d}\ninactiveBlend={hi}\n\n\
         [ColorEffects:Disabled]\nColor={w}\nColorAmount=0\nColorEffect=0\nContrastAmount=0.65\n\
         ContrastEffect=1\nIntensityAmount=0.1\nIntensityEffect=2\n\n\
         [ColorEffects:Inactive]\nEnable=false\nChangeSelectionColor=false\n",
        h = p.header.kde(),
        t = p.text.kde(),
        hi = p.header_inactive.kde(),
        d = p.text_dim.kde(),
        w = p.window.kde(),
    );
    o
}
