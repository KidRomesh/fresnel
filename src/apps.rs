//! Frost for the inside of KDE apps: a generated Kvantum theme.
//!
//! Kvantum is a drawing engine KDE apps can load. It reads two files, a list of
//! sizes and colours and an SVG with one drawing per control and state. Every
//! control here is ours by name, so none of Kvantum's stock artwork leaks in.
use crate::color::Rgb;
use crate::ini::write_atomic;
use crate::palette::Palette;
use anyhow::Result;
use std::fmt::Write;
use std::path::Path;

/// Apps whose main window must stay solid: video and drawing surfaces.
const SOLID: &str = "kaffeine,kmplayer,subtitlecomposer,kdenlive,vlc,smplayer,smplayer2,avidemux,\
avidemux2_qt4,avidemux3_qt4,avidemux3_qt5,kamoso,QtCreator,VirtualBox,VirtualBoxVM,trojita,dragon,\
digikam,lyx,krita,obs,haruna,mpv,qbittorrent";

type Paint<'a> = (&'a str, f32);

struct Sheet {
    out: String,
    x: f32,
    y: f32,
}

impl Sheet {
    /// Reserve room for a drawing, wrapping onto a new row when needed.
    fn spot(&mut self, size: f32) -> (f32, f32) {
        if self.x + size > 900.0 {
            self.x = 0.0;
            self.y += 44.0;
        }
        let at = (self.x, self.y);
        self.x += size + 4.0;
        at
    }

    /// A rounded box in nine pieces. `r` must equal the frame size in the config.
    fn boxed(&mut self, id: &str, r: f32, fill: Paint, line: Paint) {
        const M: f32 = 10.0;
        let size = r * 2.0 + M;
        let (x0, y0) = self.spot(size);
        let at = [0.0, r, r + M];
        let len = [r, M, r];
        for (row, v) in ["top", "", "bottom"].into_iter().enumerate() {
            for (col, h) in ["left", "", "right"].into_iter().enumerate() {
                let (x, y, w, h_) = (x0 + at[col], y0 + at[row], len[col], len[row]);
                let name = if v.is_empty() && h.is_empty() {
                    id.to_owned()
                } else {
                    format!("{id}-{v}{h}")
                };
                let outline = |i: f32| {
                    let l = x + if col == 0 { i } else { 0.0 };
                    let t = y + if row == 0 { i } else { 0.0 };
                    let rr = x + w - if col == 2 { i } else { 0.0 };
                    let b = y + h_ - if row == 2 { i } else { 0.0 };
                    let k = (r - i).max(0.01);
                    match (col, row) {
                        (0, 0) => format!("M{l} {b}A{k} {k} 0 0 1 {rr} {t}V{b}z"),
                        (2, 0) => format!("M{l} {t}A{k} {k} 0 0 1 {rr} {b}H{l}z"),
                        (0, 2) => format!("M{l} {t}A{k} {k} 0 0 0 {rr} {b}V{t}z"),
                        (2, 2) => format!("M{rr} {t}A{k} {k} 0 0 1 {l} {b}V{t}z"),
                        _ => format!("M{l} {t}H{rr}V{b}H{l}z"),
                    }
                };
                let _ = write!(
                    self.out,
                    "<g id=\"{name}\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h_}\" fill=\"#000\" fill-opacity=\"0\"/>"
                );
                if fill.1 > 0.0 {
                    let _ = write!(
                        self.out,
                        "<path fill=\"{}\" fill-opacity=\"{:.3}\" d=\"{}\"/>",
                        fill.0,
                        fill.1,
                        outline(0.0)
                    );
                }
                if line.1 > 0.0 && !(row == 1 && col == 1) {
                    let _ = write!(
                        self.out,
                        "<path fill=\"{}\" fill-opacity=\"{:.3}\" fill-rule=\"evenodd\" d=\"{}{}\"/>",
                        line.0,
                        line.1,
                        outline(0.0),
                        outline(1.0)
                    );
                }
                self.out.push_str("</g>\n");
            }
        }
    }

    /// A 16px picture; the drawing uses coordinates 0..16.
    fn glyph(&mut self, id: &str, art: &str) {
        let (x, y) = self.spot(16.0);
        let _ = writeln!(
            self.out,
            "<g id=\"{id}\"><rect x=\"{x}\" y=\"{y}\" width=\"16\" height=\"16\" fill=\"#000\" fill-opacity=\"0\"/>\
             <g transform=\"translate({x} {y})\">{art}</g></g>"
        );
    }
}

fn stroke(d: &str, colour: &str, alpha: f32) -> String {
    format!(
        "<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-opacity=\"{alpha}\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
    )
}

fn art(p: &Palette, pane: f32) -> String {
    let (text, dim, accent, on) = (
        p.text.hex(),
        p.text_dim.hex(),
        p.accent.hex(),
        p.on_accent.hex(),
    );
    let (sel, on_sel, view, window) = (
        p.selection.hex(),
        p.on_selection.hex(),
        p.view.hex(),
        p.window.hex(),
    );
    let (t, a) = (text.as_str(), accent.as_str());
    // Menus open over text, so their glass stays thicker.
    let popup = 1.0 - (1.0 - pane) * 0.35;
    let mut s = Sheet {
        out: String::new(),
        x: 0.0,
        y: 0.0,
    };
    let none: Paint = (t, 0.0);

    let (x, y) = s.spot(20.0);
    let _ = writeln!(
        s.out,
        "<rect id=\"f-window-normal\" x=\"{x}\" y=\"{y}\" width=\"20\" height=\"20\" fill=\"{window}\" fill-opacity=\"{pane:.3}\"/>"
    );

    for (id, r, states) in [
        (
            "f-button",
            5.0,
            [(t, 0.09), (t, 0.16), (&*sel, 0.9), (&*sel, 1.0)],
        ),
        (
            "f-tool",
            5.0,
            [(t, 0.0), (t, 0.12), (&*sel, 0.8), (&*sel, 0.9)],
        ),
        ("f-tab", 5.0, [(t, 0.04), (t, 0.10), (t, 0.16), (t, 0.16)]),
        (
            "f-item",
            5.0,
            [(t, 0.0), (t, 0.08), (&*sel, 0.95), (&*sel, 0.95)],
        ),
        (
            "f-menuitem",
            5.0,
            [(t, 0.0), (&*sel, 0.95), (&*sel, 0.95), (&*sel, 0.95)],
        ),
        ("f-bar", 3.0, [(t, 0.24), (t, 0.42), (a, 0.9), (a, 0.9)]),
    ] {
        let line = if id == "f-button" { 0.10 } else { 0.0 };
        for (state, fill) in ["normal", "focused", "pressed", "toggled"]
            .into_iter()
            .zip(states)
        {
            s.boxed(&format!("{id}-{state}"), r, fill, (t, line));
        }
        s.boxed(
            &format!("{id}-disabled"),
            r,
            (t, states[0].1 * 0.5),
            (t, line * 0.5),
        );
    }
    s.boxed("f-edit-normal", 5.0, (&view, 0.62), (t, 0.14));
    s.boxed("f-edit-focused", 5.0, (&view, 0.80), (a, 0.85));
    s.boxed("f-menu-normal", 8.0, (&window, popup), (t, 0.14));
    s.boxed("f-tip-normal", 5.0, (&window, popup), (t, 0.16));
    s.boxed("f-group-normal", 5.0, (t, 0.03), (t, 0.08));
    s.boxed("f-line-normal", 2.0, none, (t, 0.08));
    s.boxed("f-groove-normal", 2.0, (t, 0.16), none);
    s.boxed("f-groove-toggled", 2.0, (a, 1.0), none);
    s.boxed("f-progress-normal", 2.0, (t, 0.14), none);
    s.boxed("f-done-normal", 2.0, (a, 1.0), none);
    s.boxed("f-done-disabled", 2.0, (t, 0.3), none);
    s.boxed("f-focus", 5.0, none, (a, 0.7));
    s.boxed("f-focus-normal", 5.0, none, (a, 0.7));
    s.boxed("f-button-focus", 5.0, none, (a, 0.8));
    // Without one of its own, Kvantum puts a grey corner on the main button.
    s.glyph("button-default-indicator", "");

    // Arrows and tree markers
    for (state, c, al) in [
        ("normal", t, 0.8),
        ("focused", t, 1.0),
        ("pressed", &*on_sel, 1.0),
        ("toggled", &*on_sel, 1.0),
        ("disabled", &*dim, 0.4),
    ] {
        for (dir, d) in [
            ("down", "M4 6.2l4 4l4 -4"),
            ("up", "M4 9.8l4 -4l4 4"),
            ("left", "M9.8 4l-4 4l4 4"),
            ("right", "M6.2 4l4 4l-4 4"),
        ] {
            for set in ["f-arrow", "flat-arrow", "f-menuitem"] {
                s.glyph(&format!("{set}-{dir}-{state}"), &stroke(d, c, al));
            }
        }
        s.glyph(
            &format!("f-arrow-plus-{state}"),
            &stroke("M8 4v8M4 8h8", c, al),
        );
        s.glyph(&format!("f-arrow-minus-{state}"), &stroke("M4 8h8", c, al));
        s.glyph(
            &format!("f-tree-plus-{state}"),
            &stroke("M6.2 4l4 4l-4 4", c, al),
        );
        s.glyph(
            &format!("f-tree-minus-{state}"),
            &stroke("M4 6.2l4 4l4 -4", c, al),
        );
        s.glyph(
            &format!("tab-close-{state}"),
            &stroke("M5 5l6 6M11 5l-6 6", c, al * 0.8),
        );
    }

    // Tick boxes and radio buttons, also inside lists and menus
    for set in ["", "item-", "menu-"] {
        for (state, line, al) in [
            ("normal", t, 0.45),
            ("focused", a, 0.9),
            ("pressed", a, 1.0),
            ("disabled", t, 0.2),
        ] {
            let on_alpha = if state == "disabled" { 0.35 } else { 1.0 };
            let square =
                "M4.5 1.5h7a3 3 0 0 1 3 3v7a3 3 0 0 1 -3 3h-7a3 3 0 0 1 -3 -3v-7a3 3 0 0 1 3 -3z";
            let empty = format!(
                "<path d=\"{square}\" fill=\"{t}\" fill-opacity=\"0.05\" stroke=\"{line}\" stroke-opacity=\"{al}\"/>"
            );
            let full = |mark: &str| {
                format!(
                    "<path d=\"{square}\" fill=\"{a}\" fill-opacity=\"{on_alpha}\"/>{}",
                    stroke(mark, &on, 1.0)
                )
            };
            let ring = format!(
                "<circle cx=\"8\" cy=\"8\" r=\"6.5\" fill=\"{t}\" fill-opacity=\"0.05\" stroke=\"{line}\" stroke-opacity=\"{al}\"/>"
            );
            let dot = format!(
                "<circle cx=\"8\" cy=\"8\" r=\"7\" fill=\"{a}\" fill-opacity=\"{on_alpha}\"/><circle cx=\"8\" cy=\"8\" r=\"2.8\" fill=\"{on}\"/>"
            );
            s.glyph(&format!("{set}f-check-{state}"), &empty);
            s.glyph(
                &format!("{set}f-check-checked-{state}"),
                &full("M4.8 8.3l2.2 2.2l4.2 -4.6"),
            );
            s.glyph(&format!("{set}f-check-tristate-{state}"), &full("M5 8h6"));
            s.glyph(&format!("{set}f-radio-{state}"), &ring);
            s.glyph(&format!("{set}f-radio-checked-{state}"), &dot);
        }
    }
    for (state, al) in [
        ("normal", 1.0),
        ("focused", 1.0),
        ("pressed", 0.85),
        ("disabled", 0.35),
    ] {
        for name in ["f-knob", "f-knob-tickless"] {
            let c = if state == "disabled" { t } else { a };
            s.glyph(
                &format!("{name}-{state}"),
                &format!("<circle cx=\"8\" cy=\"8\" r=\"7\" fill=\"{c}\" fill-opacity=\"{al}\"/>"),
            );
        }
    }
    let handle = |al: f32| {
        format!(
            "<path d=\"M8 4v0.1M8 8v0.1M8 12v0.1\" stroke=\"{t}\" stroke-opacity=\"{al}\" stroke-width=\"2\" stroke-linecap=\"round\"/>"
        )
    };
    for (state, al) in [("normal", 0.0), ("focused", 0.6), ("pressed", 0.8)] {
        s.glyph(&format!("splitter-grip-{state}"), &handle(al));
    }
    s.glyph("resize-grip-normal", "");
    s.glyph("f-bar-handle", &handle(0.3));
    s.glyph(
        "f-bar-separator",
        &format!("<path d=\"M8 2v12\" stroke=\"{t}\" stroke-opacity=\"0.14\"/>"),
    );
    s.glyph(
        "header-separator",
        &format!("<path d=\"M8 3v10\" stroke=\"{t}\" stroke-opacity=\"0.12\"/>"),
    );
    s.glyph(
        "f-menuitem-separator",
        &format!("<path d=\"M0 8h16\" stroke=\"{t}\" stroke-opacity=\"0.12\"/>"),
    );

    let h = s.y + 48.0;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"920\" height=\"{h}\" viewBox=\"0 0 920 {h}\">\n{}</svg>\n",
        s.out
    )
}

fn config(p: &Palette) -> String {
    let c = |x: Rgb| x.hex();
    let faded = |x: Rgb, a: u8| format!("{}{a:02x}", x.hex());
    let text = |normal: &str, on: &str| {
        format!(
            "text.normal.color={normal}\ntext.normal.inactive.color={normal}\ntext.focus.color={normal}\ntext.press.color={on}\n\
             text.toggle.color={on}\ntext.toggle.inactive.color={on}\ntext.shadow=false\n"
        )
    };
    let frame = |el: &str, n: u8| {
        format!(
            "frame=true\nframe.element={el}\ninterior=true\ninterior.element={el}\nframe.top={n}\nframe.bottom={n}\nframe.left={n}\nframe.right={n}\nframe.expansion=0\n"
        )
    };
    let margin = |v: u8, h: u8| {
        format!(
            "text.margin.top={v}\ntext.margin.bottom={v}\ntext.margin.left={h}\ntext.margin.right={h}\n"
        )
    };
    let (t, on, dim) = (c(p.text), c(p.on_selection), c(p.text_dim));
    // These must stay solid: some apps (Spectacle) paint their whole window with
    // the list colour, and would end up clear with no blur behind them.
    let bare = "frame=false\ninterior=false\n";

    let mut o = format!(
        "[%General]\nauthor=Romi and Mithra\ncomment=Fresnel: glass that follows the wallpaper\n\
         composite=true\ntranslucent_windows=true\nblurring=true\npopup_blurring=true\nopaque={SOLID}\n\
         reduce_window_opacity=0\nreduce_menu_opacity=0\nno_window_pattern=true\nrespect_DE=true\n\
         menu_shadow_depth=0\ntooltip_shadow_depth=0\nmenu_blur_radius=8\ntooltip_blur_radius=5\n\
         contrast=1.00\nintensity=1.00\nsaturation=1.00\nx11drag=menubar_and_primary_toolbar\nalt_mnemonic=true\nleft_tabs=true\n\
         joined_inactive_tabs=false\nattach_active_tab=false\nmirror_doc_tabs=true\ngroup_toolbar_buttons=false\n\
         toolbar_item_spacing=2\ntoolbar_interior_spacing=2\nspread_progressbar=true\nspread_menuitems=true\nspread_header=true\n\
         scroll_width=10\nscroll_arrows=false\nscroll_min_extent=40\ntransient_scrollbar=false\nscrollbar_in_view=false\n\
         slider_width=4\nslider_handle_width=16\nslider_handle_length=16\ntickless_slider_handle_size=16\n\
         check_size=16\nprogressbar_thickness=6\ntextless_progressbar=false\nmenubar_mouse_tracking=true\n\
         toolbutton_style=1\nclick_behavior=0\ncenter_toolbar_handle=true\nmerge_menubar_with_toolbar=true\n\
         small_icon_size=16\nlarge_icon_size=32\nbutton_icon_size=16\ntoolbar_icon_size=22\n\
         vertical_spin_indicators=false\ninline_spin_indicators=true\nspin_button_width=20\n\
         combo_as_lineedit=false\nsquare_combo_button=false\ncombo_menu=true\ncombo_focus_rect=false\nhide_combo_checkboxes=true\n\
         layout_spacing=4\nlayout_margin=6\nsubmenu_overlap=0\nsubmenu_delay=200\ntooltip_delay=-1\nanimate_states=false\n\
         tree_branch_line=false\nfill_rubberband=false\ndialog_button_layout=0\ngroupbox_top_label=true\nscrollable_menu=true\nno_inactiveness=false\n\n\
         [Hacks]\ntransparent_dolphin_view=true\nblur_translucent=true\ntransparent_ktitle_label=true\ntransparent_menutitle=true\n\
         transparent_arrow_button=true\ntransparent_pcmanfm_sidepane=true\ntransparent_pcmanfm_view=false\nrespect_darkness=true\n\
         force_size_grip=false\niconless_pushbutton=false\niconless_menu=false\ndisabled_icon_opacity=60\nnormal_default_pushbutton=true\n\
         single_top_toolbar=false\ntint_on_mouseover=0\nmiddle_click_scroll=false\nno_selection_tint=true\n\n"
    );
    let _ = write!(
        o,
        "[GeneralColors]\nwindow.color={w}\ninactive.window.color={w}\nbase.color={v}\ninactive.base.color={v}\n\
         alt.base.color={va}\ninactive.alt.base.color={va}\nbutton.color={b}\nlight.color={ba}\nmid.light.color={ba}\n\
         dark.color={v}\nmid.color={b}\nhighlight.color={s}\ninactive.highlight.color={s}\ntext.color={t}\ninactive.text.color={t}\n\
         window.text.color={t}\ninactive.window.text.color={t}\nbutton.text.color={t}\ndisabled.text.color={off}\n\
         tooltip.base.color={w}\ntooltip.text.color={t}\nhighlight.text.color={on}\ninactive.highlight.text.color={on}\n\
         link.color={a}\nlink.visited.color={vis}\nprogress.indicator.text.color={t}\n\n",
        w = c(p.window),
        v = c(p.view),
        va = c(p.view_alt),
        b = c(p.button),
        ba = c(p.button_alt),
        s = c(p.selection),
        a = c(p.accent),
        vis = c(p.visited),
        off = faded(p.text_dim, 0x8c),
    );

    let base = format!(
        "{}{}{}text.margin=true\ntext.iconspacing=5\nindicator.element=f-arrow\nindicator.size=10\nmin_width=+0.2font\nmin_height=+0.2font\n",
        frame("f-button", 5),
        margin(1, 3),
        text(&t, &on)
    );
    let mut sec = |name: &str, body: String| {
        let _ = write!(
            o,
            "[{name}]\n{}{body}\n",
            if name == "PanelButtonCommand" {
                ""
            } else {
                "inherits=PanelButtonCommand\n"
            }
        );
    };
    sec("PanelButtonCommand", base + "focusFrame=true\n");
    sec("PanelButtonTool", frame("f-button", 5));
    sec("ToolbarButton", frame("f-tool", 5));
    sec("ComboBox", margin(1, 3));
    sec("DropDownButton", "indicator.element=f-arrow-down\n".into());
    sec(
        "IndicatorSpinBox",
        format!("{bare}indicator.element=f-arrow\nindicator.size=10\n"),
    );
    sec("LineEdit", frame("f-edit", 5) + &margin(1, 2));
    sec("ToolbarLineEdit", frame("f-edit", 5) + &margin(1, 2));
    sec(
        "CheckBox",
        format!(
            "frame=false\ninterior=true\ninterior.element=f-check\n{}",
            text(&t, &t)
        ),
    );
    sec(
        "RadioButton",
        format!(
            "frame=false\ninterior=true\ninterior.element=f-radio\n{}",
            text(&t, &t)
        ),
    );
    sec("Focus", "frame=true\nframe.element=f-focus\nframe.top=5\nframe.bottom=5\nframe.left=5\nframe.right=5\nframe.expansion=0\n".into());
    sec("GenericFrame", "frame=true\ninterior=false\nframe.element=f-line\ninterior.element=f-line\nframe.top=2\nframe.bottom=2\nframe.left=2\nframe.right=2\nframe.expansion=0\n".into());
    sec("GroupBox", frame("f-group", 5) + "text.margin=false\n");
    sec("Dock", bare.into());
    sec(
        "DockTitle",
        format!("{bare}text.bold=true\n{}{}", margin(3, 4), text(&dim, &t)),
    );
    sec(
        "Toolbar",
        format!(
            "{bare}indicator.element=f-bar\nindicator.size=5\ntext.margin=false\n{}",
            text(&t, &on)
        ),
    );
    sec("StatusBar", bare.into());
    sec("SizeGrip", "indicator.element=resize-grip\n".into());
    sec(
        "Splitter",
        "frame=false\ninterior=false\nindicator.element=splitter-grip\nindicator.size=16\n".into(),
    );
    for name in ["Window", "Dialog"] {
        sec(name, bare.into());
        sec(
            &format!("{name}Translucent"),
            "interior=true\ninterior.element=f-window\nframe=false\n".into(),
        );
    }
    sec("Menu", frame("f-menu", 8) + "text.shadow=false\n");
    sec(
        "MenuItem",
        format!(
            "{}{}indicator.element=f-menuitem\nindicator.size=10\n{}text.focus.color={on}\nmin_width=0\nmin_height=0\n",
            frame("f-menuitem", 5),
            margin(0, 4),
            text(&t, &on).replace(&format!("text.focus.color={t}\n"), "")
        ),
    );
    sec("MenuBar", bare.into());
    sec(
        "MenuBarItem",
        format!(
            "{}{}min_width=0\nmin_height=0\n",
            frame("f-tool", 5),
            margin(0, 3)
        ),
    );
    sec("ToolTip", frame("f-tip", 5) + &margin(1, 2) + &text(&t, &t));
    sec(
        "ItemView",
        format!(
            "{}{}{}min_width=0\nmin_height=0\n",
            frame("f-item", 5),
            margin(0, 1),
            text(&t, &on)
        ),
    );
    sec(
        "HeaderSection",
        format!("{}{}{}", frame("f-tool", 5), margin(0, 2), text(&dim, &t)),
    );
    sec(
        "TreeExpander",
        "frame=false\ninterior=false\nindicator.element=f-tree\nindicator.size=12\n".into(),
    );
    sec(
        "IndicatorArrow",
        "indicator.element=f-arrow\nindicator.size=10\n".into(),
    );
    sec(
        "Tab",
        format!(
            "{}{}{}indicator.element=tab\nindicator.size=14\n",
            frame("f-tab", 5),
            margin(1, 5),
            text(&dim, &t)
        ),
    );
    sec("TabFrame", bare.into());
    sec("TabBarFrame", bare.into());
    sec(
        "ToolboxTab",
        format!("{}{}", frame("f-tool", 5), text(&t, &on)),
    );
    sec(
        "Scrollbar",
        "indicator.element=f-arrow\nindicator.size=8\n".into(),
    );
    sec(
        "ScrollbarSlider",
        format!("{}indicator.element=none\n", frame("f-bar", 3)),
    );
    sec("ScrollbarGroove", bare.into());
    sec("Slider", frame("f-groove", 2));
    sec(
        "SliderCursor",
        "frame=false\ninterior=true\ninterior.element=f-knob\n".into(),
    );
    sec(
        "Progressbar",
        format!(
            "{}text.margin=false\n{}",
            frame("f-progress", 2),
            text(&t, &t)
        ),
    );
    sec("ProgressbarContents", frame("f-done", 2));
    o
}

/// `dir` is a folder in ~/.config/Kvantum whose name is `name`.
pub fn write(dir: &Path, name: &str, p: &Palette, pane: f32) -> Result<()> {
    write_atomic(&dir.join(format!("{name}.svg")), art(p, pane).as_bytes())?;
    write_atomic(&dir.join(format!("{name}.kvconfig")), config(p).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::{Mode, Seed};

    #[test]
    fn palette_colours_are_solid() {
        for mode in [Mode::Dark, Mode::Light] {
            let p = Palette::new(
                Seed {
                    hue: 300.0,
                    chroma: 0.1,
                    second_hue: 40.0,
                },
                mode,
            );
            for line in config(&p).lines() {
                if let Some((k, v)) = line.split_once(".color=")
                    && (k.ends_with("base") || k.ends_with("window") || k == "button")
                {
                    assert_eq!(v.len(), 7, "{line} has transparency");
                }
            }
        }
    }
}
