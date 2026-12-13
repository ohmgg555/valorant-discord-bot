//! The picture that explains stretching without a paragraph of text.
//!
//! A rounded rect stands for the physical panel; inside it the game image is
//! drawn at the geometry Windows will actually produce, with a figure that gets
//! wider as the stretch factor grows. Every edge is spring-animated, so
//! switching scaling mode shows the difference instead of stating it.

use egui::{pos2, vec2, Align2, Color32, Rect, Stroke, StrokeKind, Ui, Vec2};

use crate::anim::{Motion, SpringCfg};
use crate::i18n::{t, Lang};
use crate::sys::Scaling;
use crate::theme as th;
use crate::ui::widgets::{alpha, grad_rect, mix, surface, text};

/// How wide the image becomes, relative to correct proportions.
/// 1.0 is untouched; 1.33 is 4:3 stretched onto a 16:9 panel.
pub fn stretch_factor(native: (u32, u32), target: (u32, u32), scaling: Scaling) -> f32 {
    if target.0 == 0 || target.1 == 0 || native.1 == 0 {
        return 1.0;
    }
    match scaling {
        Scaling::Stretched | Scaling::Default => {
            let panel = native.0 as f32 / native.1 as f32;
            let image = target.0 as f32 / target.1 as f32;
            (panel / image).max(0.01)
        }
        Scaling::Aspect | Scaling::Centered => 1.0,
    }
}

pub fn panel(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    native: (u32, u32),
    target: (u32, u32),
    scaling: Scaling,
    lang: Lang,
) {
    surface(ui, rect, 14.0, th::SURF, th::LINE_SOFT, 0.5);

    let head = rect.top() + 14.0;
    text(
        ui,
        pos2(rect.left() + 16.0, head),
        Align2::LEFT_TOP,
        t(lang, "custom.preview"),
        th::fb(12.5),
        th::DIM,
    );

    // Area the drawing may use.
    let stage = Rect::from_min_max(
        pos2(rect.left() + 18.0, head + 26.0),
        pos2(rect.right() - 18.0, rect.bottom() - 44.0),
    );

    // The monitor: native aspect, as large as fits in the stage.
    let panel_aspect = if native.1 == 0 {
        16.0 / 9.0
    } else {
        native.0 as f32 / native.1 as f32
    };
    let mut pw = stage.width();
    let mut ph = pw / panel_aspect;
    if ph > stage.height() {
        ph = stage.height();
        pw = ph * panel_aspect;
    }
    let screen = Rect::from_center_size(stage.center(), vec2(pw, ph));

    // Bezel.
    ui.painter()
        .rect_filled(screen.expand(5.0), 9.0, Color32::from_rgb(0x05, 0x06, 0x09));
    ui.painter().rect_filled(screen, 5.0, Color32::BLACK);

    // Where the game image lands inside the panel.
    let image_aspect = if target.0 == 0 || target.1 == 0 {
        panel_aspect
    } else {
        target.0 as f32 / target.1 as f32
    };
    let (target_w, target_h) = match scaling {
        Scaling::Stretched | Scaling::Default => (1.0_f32, 1.0_f32),
        Scaling::Aspect => {
            let w = (image_aspect / panel_aspect).min(1.0);
            (w, 1.0)
        }
        Scaling::Centered => {
            let w = if native.0 == 0 {
                1.0
            } else {
                (target.0 as f32 / native.0 as f32).min(1.0)
            };
            let h = if native.1 == 0 {
                1.0
            } else {
                (target.1 as f32 / native.1 as f32).min(1.0)
            };
            (w, h)
        }
    };

    let aw = m.to("prev.w", target_w, SpringCfg::GENTLE);
    let ah = m.to("prev.h", target_h, SpringCfg::GENTLE);
    let image = Rect::from_center_size(
        screen.center(),
        vec2(screen.width() * aw, screen.height() * ah),
    );

    // Image: a flat scene with a horizon, so the vertical stretch is visible too.
    grad_rect(
        ui,
        image,
        3.0,
        Color32::from_rgb(0x15, 0x24, 0x33),
        Color32::from_rgb(0x2A, 0x1C, 0x22),
        true,
    );
    let horizon = image.top() + image.height() * 0.62;
    ui.painter().line_segment(
        [pos2(image.left(), horizon), pos2(image.right(), horizon)],
        Stroke::new(1.0, alpha(th::TEAL, 0.35)),
    );

    // Figure: the thing players actually judge a stretched mode by.
    let factor = stretch_factor(native, target, scaling);
    let fx = m.to("prev.factor", factor, SpringCfg::GENTLE);
    let unit = image.height() * 0.30;
    // Off-centre, so the figure and the crosshair can both be read.
    let base = pos2(image.center().x - image.width() * 0.19, horizon);
    let body_w = unit * 0.46 * fx;
    let body = Rect::from_min_max(
        pos2(base.x - body_w * 0.5, base.y - unit * 0.78),
        pos2(base.x + body_w * 0.5, base.y),
    );
    ui.painter().rect_filled(body, unit * 0.12, th::RED);
    ui.painter().add(egui::Shape::ellipse_filled(
        pos2(base.x, body.top() - unit * 0.20),
        vec2(unit * 0.21 * fx, unit * 0.20),
        mix(th::RED, Color32::WHITE, 0.25),
    ));

    // Crosshair, also stretched - the reason some players dislike 4:3.
    let ch = image.center();
    let cl = unit * 0.22;
    let cs = Stroke::new(1.3, alpha(Color32::WHITE, 0.75));
    ui.painter()
        .line_segment([pos2(ch.x - cl * fx, ch.y), pos2(ch.x + cl * fx, ch.y)], cs);
    ui.painter()
        .line_segment([pos2(ch.x, ch.y - cl), pos2(ch.x, ch.y + cl)], cs);

    ui.painter().rect_stroke(
        image,
        3.0,
        Stroke::new(1.0, alpha(Color32::WHITE, 0.12)),
        StrokeKind::Inside,
    );

    // Bars, when there are any, get a label so nobody wonders what the black is.
    if aw < 0.985 || ah < 0.985 {
        let bar_w = (screen.width() - image.width()) * 0.5;
        if bar_w > 18.0 {
            text(
                ui,
                pos2(screen.left() + bar_w * 0.5, screen.center().y),
                Align2::CENTER_CENTER,
                "—",
                th::f(11.0),
                alpha(th::FAINT, 0.9),
            );
        }
    }

    // Footer: panel size, image size, stretch factor.
    let foot_y = rect.bottom() - 24.0;
    let left = format!(
        "{}  {}x{}",
        t(lang, "custom.preview.panel"),
        native.0,
        native.1
    );
    text(
        ui,
        pos2(rect.left() + 16.0, foot_y),
        Align2::LEFT_CENTER,
        left,
        th::f(11.5),
        th::FAINT,
    );
    let factor_txt = if (fx - 1.0).abs() < 0.01 {
        format!("{}x{}  1.00x", target.0, target.1)
    } else {
        format!("{}x{}  {:.2}x wider", target.0, target.1, fx)
    };
    text(
        ui,
        pos2(rect.right() - 16.0, foot_y),
        Align2::RIGHT_CENTER,
        factor_txt,
        th::fb(11.5),
        if fx > 1.01 { th::TEAL } else { th::DIM },
    );

    // A faint scanline sheen that drifts: keeps the panel from looking static.
    let sheen_h = 26.0;
    let span = screen.height() + sheen_h;
    let y = screen.top() - sheen_h + (m.clock * 22.0) % span;
    let sheen = Rect::from_min_size(pos2(screen.left(), y), Vec2::new(screen.width(), sheen_h))
        .intersect(screen);
    if sheen.height() > 1.0 {
        grad_rect(
            ui,
            sheen,
            0.0,
            alpha(Color32::WHITE, 0.0),
            alpha(Color32::WHITE, 0.030),
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stretching_4x3_onto_16x9_widens_by_a_third() {
        let f = stretch_factor((2560, 1440), (1280, 960), Scaling::Stretched);
        assert!((f - 4.0 / 3.0).abs() < 0.001, "{f}");
    }

    #[test]
    fn other_scaling_modes_do_not_widen() {
        assert_eq!(
            stretch_factor((2560, 1440), (1280, 960), Scaling::Aspect),
            1.0
        );
        assert_eq!(
            stretch_factor((2560, 1440), (1280, 960), Scaling::Centered),
            1.0
        );
    }

    #[test]
    fn same_aspect_is_untouched_and_zeroes_are_safe() {
        let f = stretch_factor((1920, 1080), (1280, 720), Scaling::Stretched);
        assert!((f - 1.0).abs() < 0.001, "{f}");
        assert_eq!(
            stretch_factor((1920, 1080), (0, 0), Scaling::Stretched),
            1.0
        );
        assert_eq!(stretch_factor((0, 0), (1280, 960), Scaling::Stretched), 1.0);
    }
}
