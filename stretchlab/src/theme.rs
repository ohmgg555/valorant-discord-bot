//! Colour, type and the one place egui's own style is configured.

use std::sync::Arc;

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Visuals,
};

// Surfaces, darkest first. The window is nearly black so the accent and the
// preview panel carry all the brightness.
pub const BG: Color32 = Color32::from_rgb(0x09, 0x0B, 0x10);
pub const PANEL: Color32 = Color32::from_rgb(0x0E, 0x11, 0x17);
pub const SURF: Color32 = Color32::from_rgb(0x14, 0x18, 0x22);
pub const SURF_HI: Color32 = Color32::from_rgb(0x1B, 0x21, 0x2E);
pub const SURF_HI2: Color32 = Color32::from_rgb(0x23, 0x2A, 0x3A);
pub const LINE: Color32 = Color32::from_rgb(0x25, 0x2C, 0x3C);
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x1A, 0x1F, 0x2B);

// Text.
pub const TXT: Color32 = Color32::from_rgb(0xEA, 0xEE, 0xF6);
pub const DIM: Color32 = Color32::from_rgb(0x98, 0xA2, 0xB6);
pub const FAINT: Color32 = Color32::from_rgb(0x5E, 0x69, 0x7C);

// Accents.
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x46, 0x55);
pub const RED_HI: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x6A);
pub const TEAL: Color32 = Color32::from_rgb(0x19, 0xE3, 0xC4);
pub const GREEN: Color32 = Color32::from_rgb(0x46, 0xD6, 0xA0);
pub const AMBER: Color32 = Color32::from_rgb(0xFF, 0xB8, 0x4D);
pub const VIOLET: Color32 = Color32::from_rgb(0x8B, 0x7B, 0xFF);

/// Window corner radius; the Win32 frame is gone, so this is the whole shape.
pub const WIN_R: u8 = 14;
pub const CARD_R: u8 = 12;

const REG: &str = "ui";
const BOLD: &str = "ui-bold";

/// Proportional, regular weight.
pub fn f(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Proportional, bold weight. A separate family because egui has no synthetic
/// bold: the weight has to come from a second face.
pub fn fb(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

pub fn install(ctx: &Context) {
    install_fonts(ctx);
    install_style(ctx);
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();

    fonts.font_data.insert(
        REG.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        BOLD.to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/Inter-Bold.ttf"
        ))),
    );
    // Thai fallback, so the TH locale is not a row of boxes.
    fonts.font_data.insert(
        "th".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/NotoSansThai-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "th-bold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/NotoSansThai-Bold.ttf"
        ))),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec![REG.to_owned(), "th".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name(BOLD.into()),
        vec![BOLD.to_owned(), "th-bold".to_owned()],
    );
    // Monospace is never used directly, but egui needs the family to exist.
    fonts
        .families
        .insert(FontFamily::Monospace, vec![REG.to_owned()]);

    ctx.set_fonts(fonts);
}

fn install_style(ctx: &Context) {
    ctx.all_styles_mut(apply_style);
}

/// Applied to both the light and dark style slots: this app has one look.
fn apply_style(style: &mut egui::Style) {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x0B, 0x0E, 0x14);
    v.faint_bg_color = SURF;
    v.override_text_color = Some(TXT);
    v.hyperlink_color = TEAL;
    v.window_corner_radius = CornerRadius::same(WIN_R);
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_shadow = Shadow {
        offset: [0, 12],
        blur: 40,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    v.popup_shadow = v.window_shadow;
    v.selection.bg_fill = RED.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, TXT);

    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(8);
        w.bg_stroke = Stroke::new(1.0, LINE);
        w.fg_stroke = Stroke::new(1.0, TXT);
    }
    v.widgets.noninteractive.bg_fill = SURF;
    v.widgets.noninteractive.weak_bg_fill = SURF;
    v.widgets.inactive.bg_fill = SURF_HI;
    v.widgets.inactive.weak_bg_fill = SURF;
    v.widgets.hovered.bg_fill = SURF_HI2;
    v.widgets.hovered.weak_bg_fill = SURF_HI;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, SURF_HI2);
    v.widgets.active.bg_fill = SURF_HI2;
    v.widgets.active.weak_bg_fill = SURF_HI2;
    style.visuals = v;

    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = Margin::same(0);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.interact_size = egui::vec2(28.0, 26.0);

    style.text_styles = [
        (TextStyle::Small, f(11.5)),
        (TextStyle::Body, f(13.5)),
        (TextStyle::Button, f(13.5)),
        (TextStyle::Heading, fb(19.0)),
        (TextStyle::Monospace, f(13.0)),
    ]
    .into();

    // No wobble on click: the motion in this app is deliberate, not incidental.
    style.animation_time = 0.0;
}
