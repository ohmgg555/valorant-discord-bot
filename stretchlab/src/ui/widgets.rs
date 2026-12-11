//! Hand-painted widgets.
//!
//! Everything is drawn from rects, paths and meshes rather than egui's stock
//! widgets, for two reasons: the look is fully controlled, and every visual
//! property can be driven by a spring without fighting egui's own styling.
//!
//! All of these take `&mut Motion`; the springs live in the app, so the widgets
//! stay stateless.

use std::hash::Hash;

use egui::epaint::tessellator::path::rounded_rectangle;
use egui::epaint::RoundedRect;
use egui::{
    pos2, vec2, Align2, Color32, FontId, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2,
};

use crate::anim::{Motion, SpringCfg};
use crate::theme as th;

// ---------------------------------------------------------------- colour maths

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

// ---------------------------------------------------------------- paint helpers

/// Rounded rect filled with a linear gradient.
///
/// epaint has no gradient shape, so the rounded outline is tessellated and
/// turned into a triangle fan with per-vertex colours. One mesh, no clipping.
pub fn grad_rect(ui: &Ui, rect: Rect, cr: f32, a: Color32, b: Color32, vertical: bool) {
    if rect.width() <= 0.5 || rect.height() <= 0.5 {
        return;
    }
    let mut path: Vec<Pos2> = Vec::with_capacity(32);
    rounded_rectangle(&mut path, RoundedRect::new(rect, cr));
    if path.len() < 3 {
        return;
    }

    let color_at = |p: Pos2| {
        let t = if vertical {
            (p.y - rect.top()) / rect.height().max(1.0)
        } else {
            (p.x - rect.left()) / rect.width().max(1.0)
        };
        mix(a, b, t)
    };

    let mut mesh = Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, color_at(center));
    for p in &path {
        mesh.colored_vertex(*p, color_at(*p));
    }
    let n = path.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// Soft outer glow: a few expanding rounded rects at low alpha. Cheap, and it
/// reads as light rather than as a border.
pub fn glow(ui: &Ui, rect: Rect, cr: f32, color: Color32, strength: f32) {
    if strength <= 0.001 {
        return;
    }
    const LAYERS: usize = 5;
    for i in 0..LAYERS {
        let grow = 2.0 + i as f32 * 3.2;
        let a = strength * 0.085 * (1.0 - i as f32 / LAYERS as f32);
        ui.painter()
            .rect_filled(rect.expand(grow), cr + grow * 0.6, alpha(color, a));
    }
}

/// Card background: fill, hairline border, and an optional top highlight that
/// makes the surface read as lit from above.
pub fn surface(ui: &Ui, rect: Rect, cr: f32, fill: Color32, border: Color32, highlight: f32) {
    ui.painter().rect_filled(rect, cr, fill);
    if highlight > 0.0 {
        let hi = Rect::from_min_max(
            rect.min,
            pos2(rect.max.x, rect.min.y + rect.height() * 0.55),
        );
        grad_rect(
            ui,
            hi,
            cr,
            alpha(Color32::WHITE, 0.035 * highlight),
            alpha(Color32::WHITE, 0.0),
            true,
        );
    }
    ui.painter()
        .rect_stroke(rect, cr, Stroke::new(1.0, border), StrokeKind::Inside);
}

pub fn text(ui: &Ui, pos: Pos2, align: Align2, s: impl ToString, font: FontId, color: Color32) {
    ui.painter().text(pos, align, s, font, color);
}

/// Width this string will occupy, measured with the real font.
pub fn text_width(ui: &Ui, s: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(s.to_owned(), font, Color32::WHITE)
        .rect
        .width()
}

/// Text truncated to `max_w` with an ellipsis, measured with the real font.
pub fn text_clipped(
    ui: &Ui,
    pos: Pos2,
    align: Align2,
    s: &str,
    font: FontId,
    color: Color32,
    max_w: f32,
) {
    let galley = ui
        .painter()
        .layout_no_wrap(s.to_owned(), font.clone(), color);
    if galley.rect.width() <= max_w {
        ui.painter().text(pos, align, s, font, color);
        return;
    }
    let mut out = s.to_owned();
    while !out.is_empty() {
        out.pop();
        let probe = format!("{out}…");
        let g = ui
            .painter()
            .layout_no_wrap(probe.clone(), font.clone(), color);
        if g.rect.width() <= max_w {
            ui.painter().text(pos, align, probe, font, color);
            return;
        }
    }
}

// ---------------------------------------------------------------- interaction

/// Hover and press springs for a rect, plus the raw response.
pub struct Hit {
    pub resp: Response,
    pub hover: f32,
    pub press: f32,
}

pub fn hit(
    ui: &mut Ui,
    m: &mut Motion,
    key: impl Hash + Copy + std::fmt::Debug,
    rect: Rect,
    enabled: bool,
) -> Hit {
    let id = ui.scope_id().with(key);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, id, sense);
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hover = m.to((key, 0u8), hovered as u8 as f32, SpringCfg::SNAPPY);
    let press = m.to((key, 1u8), pressed as u8 as f32, SpringCfg::SNAPPY);
    Hit { resp, hover, press }
}

// ---------------------------------------------------------------- icons

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Monitor,
    Sliders,
    Bookmark,
    Gear,
    Play,
    Check,
    Cross,
    Minus,
    Stretch,
    Bolt,
    Shield,
    Trash,
}

/// Draws `icon` centred in `rect`, scaled to its smaller side.
pub fn icon(ui: &Ui, rect: Rect, which: Icon, color: Color32, weight: f32) {
    let p = ui.painter();
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let st = Stroke::new(weight, color);
    let u = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);

    match which {
        Icon::Monitor => {
            let body = Rect::from_center_size(c - vec2(0.0, 0.06 * s), vec2(s * 0.84, s * 0.60));
            p.rect_stroke(body, s * 0.08, st, StrokeKind::Inside);
            p.line_segment([u(-0.16, 0.34), u(0.16, 0.34)], st);
            p.line_segment([u(0.0, 0.24), u(0.0, 0.34)], st);
        }
        Icon::Sliders => {
            for (i, kx) in [(-0.26_f32, -0.10_f32), (0.0, 0.18), (0.26, -0.22)] {
                let y = i;
                p.line_segment([u(-0.36, y), u(0.36, y)], st);
                p.circle_filled(u(kx, y), s * 0.09, color);
            }
        }
        Icon::Bookmark => {
            let pts = vec![
                u(-0.26, -0.36),
                u(0.26, -0.36),
                u(0.26, 0.36),
                u(0.0, 0.14),
                u(-0.26, 0.36),
            ];
            p.add(Shape::closed_line(pts, st));
        }
        Icon::Gear => {
            p.circle_stroke(c, s * 0.20, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sa, ca) = a.sin_cos();
                p.line_segment([u(ca * 0.28, sa * 0.28), u(ca * 0.40, sa * 0.40)], st);
            }
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![u(-0.18, -0.30), u(0.32, 0.0), u(-0.18, 0.30)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Check => {
            p.line_segment([u(-0.30, 0.02), u(-0.08, 0.24)], st);
            p.line_segment([u(-0.08, 0.24), u(0.30, -0.24)], st);
        }
        Icon::Cross => {
            p.line_segment([u(-0.26, -0.26), u(0.26, 0.26)], st);
            p.line_segment([u(0.26, -0.26), u(-0.26, 0.26)], st);
        }
        Icon::Minus => {
            p.line_segment([u(-0.28, 0.0), u(0.28, 0.0)], st);
        }
        Icon::Stretch => {
            // Two arrows pushing outward: the idea of the whole app.
            p.line_segment([u(-0.38, 0.0), u(-0.06, 0.0)], st);
            p.line_segment([u(-0.38, 0.0), u(-0.24, -0.12)], st);
            p.line_segment([u(-0.38, 0.0), u(-0.24, 0.12)], st);
            p.line_segment([u(0.06, 0.0), u(0.38, 0.0)], st);
            p.line_segment([u(0.38, 0.0), u(0.24, -0.12)], st);
            p.line_segment([u(0.38, 0.0), u(0.24, 0.12)], st);
        }
        Icon::Bolt => {
            p.add(Shape::convex_polygon(
                vec![
                    u(0.08, -0.38),
                    u(-0.24, 0.06),
                    u(-0.02, 0.06),
                    u(-0.10, 0.38),
                    u(0.24, -0.08),
                    u(0.02, -0.08),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Shield => {
            let pts = vec![
                u(0.0, -0.36),
                u(0.28, -0.22),
                u(0.28, 0.08),
                u(0.0, 0.36),
                u(-0.28, 0.08),
                u(-0.28, -0.22),
            ];
            p.add(Shape::closed_line(pts, st));
        }
        Icon::Trash => {
            p.line_segment([u(-0.28, -0.20), u(0.28, -0.20)], st);
            p.line_segment([u(-0.12, -0.20), u(-0.10, -0.30)], st);
            p.line_segment([u(0.12, -0.20), u(0.10, -0.30)], st);
            let body = Rect::from_center_size(c + vec2(0.0, 0.10 * s), vec2(s * 0.40, s * 0.44));
            p.rect_stroke(body, s * 0.06, st, StrokeKind::Inside);
        }
    }
}

// ---------------------------------------------------------------- controls

/// Sidebar entry. The active marker itself is drawn by the caller so it can
/// slide between items.
pub fn nav_item(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    label: &str,
    which: Icon,
    active: bool,
) -> bool {
    let h = hit(ui, m, ("nav", label), rect, true);
    let lift = h.hover * 1.5 - h.press * 1.0;
    let r = rect.translate(vec2(lift, 0.0));

    let bg_t = if active { 1.0 } else { h.hover * 0.55 };
    if bg_t > 0.01 {
        ui.painter().rect_filled(
            r,
            10.0,
            alpha(if active { th::SURF_HI } else { th::SURF }, bg_t),
        );
    }
    // Dim when idle, full white when active or hovered.
    let col = mix(th::DIM, th::TXT, if active { 1.0 } else { h.hover });
    let icon_rect = Rect::from_center_size(pos2(r.left() + 26.0, r.center().y), Vec2::splat(18.0));
    icon(
        ui,
        icon_rect,
        which,
        if active { th::RED } else { col },
        1.6,
    );
    text(
        ui,
        pos2(r.left() + 46.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        if active { th::fb(13.5) } else { th::f(13.5) },
        col,
    );
    h.resp.clicked()
}

/// The big APPLY button: gradient body, glow that breathes while idle, and a
/// press that sinks instead of shrinking (less jitter at 240 Hz).
pub fn primary_button(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    key: impl Hash + Copy + std::fmt::Debug,
    label: &str,
    enabled: bool,
    busy: bool,
) -> bool {
    let h = hit(ui, m, ("primary", key), rect, enabled && !busy);
    let sink = h.press * 1.5;
    let r = rect.translate(vec2(0.0, sink)).shrink(h.press * 0.5);
    let cr = 12.0;

    let breathe = if enabled && !busy {
        0.45 + 0.25 * crate::anim::pulse(m.clock, 3.2)
    } else {
        0.0
    };
    let g = (breathe + h.hover * 0.8).min(1.4);
    if enabled {
        glow(ui, r, cr, th::RED, g);
    }

    let (a, b) = if !enabled {
        (th::SURF_HI, th::SURF)
    } else {
        (
            mix(th::RED, th::RED_HI, 0.15 + h.hover * 0.55),
            mix(
                th::RED,
                Color32::from_rgb(0xD7, 0x2B, 0x45),
                0.55 - h.hover * 0.25,
            ),
        )
    };
    grad_rect(ui, r, cr, a, b, true);
    ui.painter().rect_stroke(
        r,
        cr,
        Stroke::new(1.0, alpha(Color32::WHITE, 0.10 + h.hover * 0.12)),
        StrokeKind::Inside,
    );

    let label_col = if enabled { Color32::WHITE } else { th::FAINT };
    if busy {
        spinner(
            ui,
            m,
            Rect::from_center_size(r.center(), Vec2::splat(20.0)),
            label_col,
        );
    } else {
        // Icon + label centred as one measured group.
        let font = th::fb(14.5);
        let label_w = text_width(ui, label, font.clone()).min(r.width() - 48.0);
        let group_w = 17.0 + 11.0 + label_w;
        let start = r.center().x - group_w * 0.5;
        icon(
            ui,
            Rect::from_center_size(pos2(start + 8.5, r.center().y), Vec2::splat(17.0)),
            Icon::Stretch,
            label_col,
            1.8,
        );
        text_clipped(
            ui,
            pos2(start + 28.0, r.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            label_col,
            label_w + 1.0,
        );
    }
    h.resp.clicked()
}

/// Quieter button for secondary actions.
// Every argument is a distinct visual decision; a struct here would be a bag of
// the same fields with more ceremony.
#[allow(clippy::too_many_arguments)]
pub fn ghost_button(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    key: impl Hash + Copy + std::fmt::Debug,
    label: &str,
    which: Option<Icon>,
    accent: Color32,
    enabled: bool,
) -> bool {
    let h = hit(ui, m, ("ghost", key), rect, enabled);
    let r = rect.translate(vec2(0.0, h.press * 1.0));
    let fill = mix(th::SURF, th::SURF_HI2, h.hover);
    surface(ui, r, 10.0, fill, mix(th::LINE, accent, h.hover * 0.7), 0.6);
    let col = if enabled {
        mix(th::DIM, accent, h.hover.max(0.25))
    } else {
        th::FAINT
    };
    // Icon and label are centred as one group, measured, so a long label never
    // runs into its own icon.
    let font = th::f(13.0);
    let label_w = text_width(ui, label, font.clone()).min(r.width() - 44.0);
    let icon_w = if which.is_some() { 16.0 } else { 0.0 };
    let gap = if which.is_some() { 9.0 } else { 0.0 };
    let group_w = icon_w + gap + label_w;
    let start = r.center().x - group_w * 0.5;
    if let Some(ic) = which {
        icon(
            ui,
            Rect::from_center_size(
                pos2(start + icon_w * 0.5, r.center().y),
                Vec2::splat(icon_w),
            ),
            ic,
            col,
            1.6,
        );
    }
    text_clipped(
        ui,
        pos2(start + icon_w + gap, r.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        col,
        label_w + 1.0,
    );
    h.resp.clicked()
}

/// Small selectable pill, used for resolutions and refresh rates.
pub fn chip(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    key: impl Hash + Copy + std::fmt::Debug,
    label: &str,
    selected: bool,
    accent: Color32,
) -> bool {
    let h = hit(ui, m, ("chip", key), rect, true);
    let sel = m.to(("chipsel", key), selected as u8 as f32, SpringCfg::SMOOTH);
    let r = rect.translate(vec2(0.0, -h.hover * 1.0 + h.press * 1.5));
    let cr = r.height() * 0.5;

    if sel > 0.01 {
        glow(ui, r, cr, accent, sel * 0.5);
        grad_rect(
            ui,
            r,
            cr,
            alpha(accent, 0.22 * sel),
            alpha(accent, 0.10 * sel),
            true,
        );
    }
    ui.painter().rect_filled(
        r,
        cr,
        alpha(th::SURF_HI, (1.0 - sel) * (0.55 + h.hover * 0.45)),
    );
    ui.painter().rect_stroke(
        r,
        cr,
        Stroke::new(1.0, mix(th::LINE, accent, sel.max(h.hover * 0.5))),
        StrokeKind::Inside,
    );
    text(
        ui,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        if selected { th::fb(12.5) } else { th::f(12.5) },
        mix(
            th::DIM,
            if selected { th::TXT } else { accent },
            sel.max(h.hover),
        ),
    );
    h.resp.clicked()
}

/// iOS-style switch. Returns true on the frame it is clicked.
pub fn toggle(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    key: impl Hash + Copy + std::fmt::Debug,
    on: bool,
) -> bool {
    let track = Rect::from_center_size(rect.center(), vec2(42.0, 23.0));
    let h = hit(ui, m, ("toggle", key), track.expand(4.0), true);
    let t = m.to(("togglev", key), on as u8 as f32, SpringCfg::SMOOTH);
    let cr = track.height() * 0.5;

    let fill = mix(th::SURF_HI2, th::GREEN, t);
    if t > 0.02 {
        glow(ui, track, cr, th::GREEN, t * 0.5);
    }
    ui.painter().rect_filled(track, cr, fill);
    ui.painter().rect_stroke(
        track,
        cr,
        Stroke::new(1.0, mix(th::LINE, alpha(Color32::WHITE, 0.3), t)),
        StrokeKind::Inside,
    );

    let pad = 2.5;
    let knob_r = cr - pad;
    let x = egui::lerp((track.left() + cr)..=(track.right() - cr), t);
    let knob = pos2(x, track.center().y);
    ui.painter()
        .circle_filled(knob, knob_r + h.hover * 0.8, Color32::WHITE);
    h.resp.clicked()
}

/// Segmented control with a pill that slides to the selection.
pub fn segmented(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    key: impl Hash + Copy + std::fmt::Debug,
    labels: &[&str],
    selected: usize,
    accent: Color32,
) -> Option<usize> {
    let n = labels.len().max(1);
    surface(ui, rect, 11.0, th::SURF, th::LINE_SOFT, 0.3);
    let seg_w = (rect.width() - 6.0) / n as f32;
    let target = selected as f32;
    let pos = m.to(("segpos", key), target, SpringCfg::SMOOTH);

    let pill = Rect::from_min_size(
        pos2(rect.left() + 3.0 + pos * seg_w, rect.top() + 3.0),
        vec2(seg_w, rect.height() - 6.0),
    );
    glow(ui, pill, 9.0, accent, 0.35);
    grad_rect(
        ui,
        pill,
        9.0,
        alpha(accent, 0.30),
        alpha(accent, 0.16),
        true,
    );
    ui.painter().rect_stroke(
        pill,
        9.0,
        Stroke::new(1.0, alpha(accent, 0.55)),
        StrokeKind::Inside,
    );

    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let seg = Rect::from_min_size(
            pos2(rect.left() + 3.0 + i as f32 * seg_w, rect.top() + 3.0),
            vec2(seg_w, rect.height() - 6.0),
        );
        let h = hit(ui, m, ("seg", key, i), seg, true);
        let active = i == selected;
        let col = mix(
            th::DIM,
            if active { th::TXT } else { accent },
            if active { 1.0 } else { h.hover },
        );
        text_clipped(
            ui,
            seg.center(),
            Align2::CENTER_CENTER,
            label,
            if active { th::fb(12.5) } else { th::f(12.5) },
            col,
            seg_w - 10.0,
        );
        if h.resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Numeric stepper: minus, value, plus. Holding a side repeats.
pub fn stepper(
    ui: &mut Ui,
    m: &mut Motion,
    rect: Rect,
    key: impl Hash + Copy + std::fmt::Debug,
    value: u32,
    step: u32,
    range: (u32, u32),
) -> Option<u32> {
    surface(ui, rect, 10.0, th::SURF, th::LINE_SOFT, 0.4);
    let btn = rect.height();
    let minus = Rect::from_min_size(rect.min, vec2(btn, btn));
    let plus = Rect::from_min_size(pos2(rect.right() - btn, rect.top()), vec2(btn, btn));

    let mut out = None;
    for (side, is_plus) in [(minus, false), (plus, true)] {
        let h = hit(ui, m, ("step", key, is_plus), side, true);
        let c = mix(th::DIM, th::TXT, h.hover);
        ui.painter()
            .rect_filled(side.shrink(3.0), 8.0, alpha(th::SURF_HI, h.hover * 0.9));
        let ir = Rect::from_center_size(side.center(), Vec2::splat(14.0));
        if is_plus {
            icon(ui, ir, Icon::Minus, c, 1.7);
            ui.painter().line_segment(
                [
                    pos2(side.center().x, side.center().y - 5.0),
                    pos2(side.center().x, side.center().y + 5.0),
                ],
                Stroke::new(1.7, c),
            );
        } else {
            icon(ui, ir, Icon::Minus, c, 1.7);
        }
        // Click or hold-to-repeat (every 60 ms once held for 350 ms).
        let held = h.resp.is_pointer_button_down_on();
        let repeat_key = ("stephold", key, is_plus);
        let held_for = if held {
            m.to(repeat_key, 1.0, SpringCfg::GENTLE)
        } else {
            m.to(repeat_key, 0.0, SpringCfg::SNAPPY)
        };
        let fires = h.resp.clicked() || (held && held_for > 0.92 && m.clock % 0.06 < m.dt());
        if fires {
            let delta = step as i64 * if is_plus { 1 } else { -1 };
            let next = (value as i64 + delta).clamp(range.0 as i64, range.1 as i64) as u32;
            if next != value {
                out = Some(next);
            }
        }
    }
    text(
        ui,
        rect.center(),
        Align2::CENTER_CENTER,
        value,
        th::fb(15.0),
        th::TXT,
    );
    out
}

/// Progress ring, drawn clockwise from 12 o'clock.
pub fn ring(ui: &Ui, center: Pos2, radius: f32, frac: f32, width: f32, color: Color32) {
    let p = ui.painter();
    p.circle_stroke(center, radius, Stroke::new(width, alpha(th::LINE, 0.9)));
    let frac = frac.clamp(0.0, 1.0);
    if frac <= 0.0 {
        return;
    }
    let steps = (frac * 72.0).ceil().max(2.0) as usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a =
            -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * (i as f32 / steps as f32);
        pts.push(center + vec2(a.cos(), a.sin()) * radius);
    }
    p.add(Shape::line(pts, Stroke::new(width, color)));
}

/// Indeterminate spinner for the moment the driver is switching modes.
pub fn spinner(ui: &Ui, m: &Motion, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let t = m.clock * 1.6;
    let span = 0.25 + 0.35 * (0.5 + 0.5 * (m.clock * 3.0).sin());
    let steps = 24;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = std::f32::consts::TAU * (t + span * i as f32 / steps as f32);
        pts.push(c + vec2(a.cos(), a.sin()) * r);
    }
    ui.painter().add(Shape::line(pts, Stroke::new(2.4, color)));
}

/// Small coloured label, e.g. `4:3` or `ADMIN`.
pub fn badge(ui: &Ui, rect: Rect, label: &str, color: Color32, solid: bool) {
    let cr = rect.height() * 0.5;
    if solid {
        ui.painter().rect_filled(rect, cr, color);
    } else {
        ui.painter().rect_filled(rect, cr, alpha(color, 0.14));
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, alpha(color, 0.45)),
            StrokeKind::Inside,
        );
    }
    text(
        ui,
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        th::fb(10.5),
        if solid { Color32::BLACK } else { color },
    );
}
