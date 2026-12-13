//! The four pages. Layout is explicit rects: at this size a hand layout is
//! shorter than fighting a layout engine, and it lets every element be animated.

use egui::{pos2, vec2, Align2, Color32, Rect, ScrollArea, TextEdit, UiBuilder, Vec2};

use crate::anim::{stagger, SpringCfg};
use crate::app::{App, Tone};
use crate::config::{Preset, PresetAccent, Profile, COMMON_STRETCHED, PRESETS};
use crate::i18n::t;
use crate::sys::{Mode, Scaling};
use crate::theme as th;
use crate::ui::preview;
use crate::ui::widgets::{self as w, Icon};

/// Vertical cursor for stacking rows in a column.
struct Stack {
    x: f32,
    y: f32,
    w: f32,
}

impl Stack {
    fn new(rect: Rect) -> Self {
        Self {
            x: rect.left(),
            y: rect.top(),
            w: rect.width(),
        }
    }

    fn row(&mut self, h: f32) -> Rect {
        let r = Rect::from_min_size(pos2(self.x, self.y), vec2(self.w, h));
        self.y += h;
        r
    }

    fn gap(&mut self, g: f32) {
        self.y += g;
    }
}

fn accent_of(a: PresetAccent) -> Color32 {
    match a {
        PresetAccent::Hot => th::RED,
        PresetAccent::Cool => th::TEAL,
        PresetAccent::Neutral => th::VIOLET,
    }
}

impl App {
    // ------------------------------------------------------------------- home

    pub fn page_home(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut s = Stack::new(rect);
        let enter = self.page_enter;

        self.display_card(ui, s.row(108.0), stagger(enter, 0, 0.05, 0.42));
        s.gap(22.0);

        let head = s.row(18.0);
        let ha = stagger(enter, 1, 0.05, 0.42);
        w::text(
            ui,
            pos2(head.left(), head.center().y),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "home.presets"),
            th::fb(13.5),
            w::alpha(th::TXT, ha),
        );
        w::text(
            ui,
            pos2(head.right(), head.center().y),
            Align2::RIGHT_CENTER,
            t(self.cfg.lang, "home.presets.sub"),
            th::f(11.0),
            w::alpha(th::FAINT, ha),
        );
        s.gap(12.0);

        // 3 x 2 preset grid.
        let cols = 3.0;
        let gap = 12.0;
        let cw = (rect.width() - gap * (cols - 1.0)) / cols;
        let ch = 94.0;
        let grid_top = s.y;
        let native = self.native();
        let current = self.current();
        let mut chosen: Option<(Mode, Scaling)> = None;

        for (i, preset) in PRESETS.iter().enumerate() {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let r = Rect::from_min_size(
                pos2(rect.left() + col * (cw + gap), grid_top + row * (ch + gap)),
                vec2(cw, ch),
            );
            let t_in = stagger(enter, 2 + i, 0.045, 0.40);
            if let Some(pick) = self.preset_card(ui, r, preset, i, native, current, t_in) {
                chosen = Some(pick);
            }
        }
        s.y = grid_top + ch * 2.0 + gap;
        s.gap(20.0);

        // Action row.
        let actions = s.row(48.0);
        let apply_w = 224.0;
        let apply = Rect::from_min_size(actions.min, vec2(apply_w, actions.height()));
        let busy = self.busy;
        let can = !self.mons.is_empty();
        if w::primary_button(
            ui,
            &mut self.motion,
            apply,
            "home.apply",
            t(self.cfg.lang, "home.apply"),
            can,
            busy,
        ) {
            let m = Mode::new(self.custom.w, self.custom.h, self.custom.hz);
            chosen = Some((m, self.custom.scaling));
        }

        let launch = Rect::from_min_size(
            pos2(apply.right() + 12.0, actions.top()),
            vec2(222.0, actions.height()),
        );
        if w::ghost_button(
            ui,
            &mut self.motion,
            launch,
            "home.launch",
            t(self.cfg.lang, "home.launch"),
            Some(Icon::Play),
            th::TEAL,
            can,
        ) {
            let m = Mode::new(self.custom.w, self.custom.h, self.custom.hz);
            self.apply(m, self.custom.scaling, true);
        }

        let restore = Rect::from_min_size(
            pos2(actions.right() - 170.0, actions.top()),
            vec2(170.0, actions.height()),
        );
        if w::ghost_button(
            ui,
            &mut self.motion,
            restore,
            "home.restore",
            t(self.cfg.lang, "home.restore"),
            Some(Icon::Monitor),
            th::DIM,
            can,
        ) {
            self.restore_everything();
        }

        s.gap(14.0);
        let hint = s.row(16.0);
        w::icon(
            ui,
            Rect::from_center_size(pos2(hint.left() + 7.0, hint.center().y), Vec2::splat(13.0)),
            Icon::Bolt,
            th::AMBER,
            1.4,
        );
        w::text(
            ui,
            pos2(hint.left() + 20.0, hint.center().y),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "home.in_game"),
            th::f(11.0),
            th::FAINT,
        );

        if self.need_admin {
            let bar = Rect::from_min_size(
                pos2(rect.left(), hint.bottom() + 10.0),
                vec2(rect.width(), 38.0),
            );
            w::surface(
                ui,
                bar,
                10.0,
                w::alpha(th::AMBER, 0.10),
                w::alpha(th::AMBER, 0.45),
                0.0,
            );
            w::text(
                ui,
                pos2(bar.left() + 14.0, bar.center().y),
                Align2::LEFT_CENTER,
                t(self.cfg.lang, "settings.scaling_write.note"),
                th::f(11.0),
                th::AMBER,
            );
            let btn = Rect::from_min_size(
                pos2(bar.right() - 196.0, bar.top() + 4.0),
                vec2(186.0, 30.0),
            );
            if w::ghost_button(
                ui,
                &mut self.motion,
                btn,
                "home.elevate",
                t(self.cfg.lang, "settings.elevate"),
                Some(Icon::Shield),
                th::AMBER,
                true,
            ) {
                self.elevate();
            }
        }

        if let Some((mode, scaling)) = chosen {
            self.apply(mode, scaling, false);
        }
    }

    /// The card at the top of the home page: what the display is doing now.
    fn display_card(&mut self, ui: &mut egui::Ui, rect: Rect, t_in: f32) {
        let r = rect.translate(vec2(0.0, (1.0 - t_in) * 10.0));
        w::surface(
            ui,
            r,
            th::CARD_R as f32,
            w::alpha(th::SURF, t_in),
            w::alpha(th::LINE, t_in),
            t_in,
        );

        let name = self
            .mon()
            .map(|m| m.name.clone())
            .unwrap_or_else(|| t(self.cfg.lang, "status.no_display").to_owned());
        let device = self.mon().map(|m| m.device.clone()).unwrap_or_default();
        let cur = self.current();
        let nat = self.native();

        w::text(
            ui,
            pos2(r.left() + 18.0, r.top() + 20.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "home.display"),
            th::fb(10.5),
            w::alpha(th::FAINT, t_in),
        );
        w::text_clipped(
            ui,
            pos2(r.left() + 18.0, r.top() + 42.0),
            Align2::LEFT_CENTER,
            &name,
            th::fb(15.0),
            w::alpha(th::TXT, t_in),
            r.width() * 0.45,
        );
        w::text_clipped(
            ui,
            pos2(r.left() + 18.0, r.top() + 62.0),
            Align2::LEFT_CENTER,
            &device,
            th::f(10.5),
            w::alpha(th::FAINT, t_in),
            r.width() * 0.45,
        );

        // Current mode, large.
        let big_y = r.bottom() - 28.0;
        w::text(
            ui,
            pos2(r.left() + 18.0, big_y),
            Align2::LEFT_CENTER,
            format!("{} x {}", cur.w, cur.h),
            th::fb(22.0),
            w::alpha(th::TXT, t_in),
        );
        let big_text = format!("{} x {}", cur.w, cur.h);
        let w_big = 18.0 + 12.0 + w::text_width(ui, &big_text, th::fb(22.0));
        w::text(
            ui,
            pos2(r.left() + w_big, big_y + 1.0),
            Align2::LEFT_CENTER,
            format!("{} Hz", cur.hz),
            th::fb(12.5),
            w::alpha(th::TEAL, t_in),
        );
        let hz_w = w::text_width(ui, &format!("{} Hz", cur.hz), th::fb(12.5));
        let badge = Rect::from_min_size(
            pos2(r.left() + w_big + hz_w + 14.0, big_y - 9.0),
            vec2(46.0, 18.0),
        );
        w::badge(ui, badge, &cur.aspect_label(), th::VIOLET, false);

        // Right column: native + scaling state.
        let rx = r.right() - 18.0;
        w::text(
            ui,
            pos2(rx, r.top() + 24.0),
            Align2::RIGHT_CENTER,
            t(self.cfg.lang, "home.native"),
            th::f(10.5),
            w::alpha(th::FAINT, t_in),
        );
        w::text(
            ui,
            pos2(rx, r.top() + 42.0),
            Align2::RIGHT_CENTER,
            nat.label(),
            th::fb(12.5),
            w::alpha(th::DIM, t_in),
        );

        let scal_key = self.scaling.map_or("scaling.default", |s| match s {
            Scaling::Stretched => "scaling.stretched",
            Scaling::Aspect => "scaling.aspect",
            Scaling::Centered => "scaling.centered",
            Scaling::Default => "scaling.default",
        });
        let on = self.scaling == Some(Scaling::Stretched);
        w::text(
            ui,
            pos2(rx, r.bottom() - 42.0),
            Align2::RIGHT_CENTER,
            t(self.cfg.lang, "home.stretch"),
            th::f(10.5),
            w::alpha(th::FAINT, t_in),
        );
        let state = t(self.cfg.lang, scal_key);
        let tone = if on { th::GREEN } else { th::AMBER };
        let bw = 20.0 + state.chars().count() as f32 * 7.0;
        let b = Rect::from_min_size(pos2(rx - bw, r.bottom() - 34.0), vec2(bw, 20.0));
        w::badge(ui, b, state, w::alpha(tone, t_in), false);

        // Monitor picker, only when there is a choice to make.
        if self.mons.len() > 1 {
            let names: Vec<String> = self.mons.iter().map(|m| m.name.clone()).collect();
            let mut x = r.center().x - 40.0;
            for (i, n) in names.iter().enumerate() {
                let label = n.split("  ").next().unwrap_or(n);
                let cw = 30.0 + label.chars().count().min(14) as f32 * 6.5;
                let chip = Rect::from_min_size(pos2(x, r.top() + 14.0), vec2(cw, 24.0));
                if w::chip(
                    ui,
                    &mut self.motion,
                    chip,
                    ("mon", i),
                    label,
                    self.sel == i,
                    th::TEAL,
                ) {
                    self.sel = i;
                    let cur = self.current();
                    self.custom.w = cur.w;
                    self.custom.h = cur.h;
                    self.custom.hz = cur.hz;
                }
                x += cw + 6.0;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn preset_card(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        preset: &Preset,
        index: usize,
        native: Mode,
        current: Mode,
        t_in: f32,
    ) -> Option<(Mode, Scaling)> {
        let (pw, ph) = if preset.w == 0 {
            (native.w, native.h)
        } else {
            (preset.w, preset.h)
        };
        let is_native = preset.w == 0;
        let accent = accent_of(preset.accent);
        let selected = current.w == pw && current.h == ph;

        let h = w::hit(ui, &mut self.motion, ("preset", index), rect, true);
        let lift = h.hover * 4.0 - h.press * 2.0;
        let r = rect
            .translate(vec2(0.0, -lift + (1.0 - t_in) * 14.0))
            .shrink(h.press * 0.6);

        let sel = self.motion.to(
            ("presetsel", index),
            selected as u8 as f32,
            SpringCfg::SMOOTH,
        );
        w::glow(
            ui,
            r,
            th::CARD_R as f32,
            accent,
            (h.hover * 0.7 + sel * 0.5) * t_in,
        );
        let fill = w::mix(th::SURF, th::SURF_HI, h.hover * 0.8 + sel * 0.4);
        w::surface(
            ui,
            r,
            th::CARD_R as f32,
            w::alpha(fill, t_in),
            w::alpha(w::mix(th::LINE, accent, (h.hover * 0.8).max(sel)), t_in),
            t_in,
        );

        // Accent stripe down the left edge, growing on hover.
        let stripe = Rect::from_min_size(
            pos2(r.left() + 1.0, r.top() + 10.0),
            vec2(3.0, (r.height() - 20.0) * (0.25 + 0.75 * h.hover.max(sel))),
        );
        ui.painter()
            .rect_filled(stripe, 2.0, w::alpha(accent, t_in * 0.9));

        let mode = Mode::new(pw, ph, 0);
        w::text(
            ui,
            pos2(r.left() + 16.0, r.top() + 20.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, &format!("preset.{}", preset.key)),
            th::fb(13.0),
            w::alpha(th::TXT, t_in),
        );
        w::text(
            ui,
            pos2(r.left() + 16.0, r.bottom() - 36.0),
            Align2::LEFT_CENTER,
            format!("{} x {}", pw, ph),
            th::fb(17.0),
            w::alpha(if selected { accent } else { th::TXT }, t_in),
        );
        w::text_clipped(
            ui,
            pos2(r.left() + 16.0, r.bottom() - 16.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, &format!("preset.{}.note", preset.key)),
            th::f(10.5),
            w::alpha(th::FAINT, t_in),
            r.width() - 32.0,
        );
        let ar = Rect::from_min_size(pos2(r.right() - 52.0, r.top() + 12.0), vec2(40.0, 17.0));
        w::badge(ui, ar, &mode.aspect_label(), w::alpha(accent, t_in), false);

        if selected {
            let dot = pos2(r.right() - 18.0, r.bottom() - 18.0);
            ui.painter().circle_filled(dot, 3.0 * sel, accent);
        }

        if h.resp.clicked() {
            self.custom.w = pw;
            self.custom.h = ph;
            self.custom.hz = 0;
            let scaling = if is_native {
                Scaling::Default
            } else {
                Scaling::Stretched
            };
            self.custom.scaling = scaling;
            return Some((mode, scaling));
        }
        None
    }

    // ----------------------------------------------------------------- custom

    pub fn page_custom(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let enter = self.page_enter;
        let mut s = Stack::new(rect);
        let head = s.row(46.0);
        w::text(
            ui,
            pos2(head.left(), head.top() + 10.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "custom.title"),
            th::fb(17.0),
            w::alpha(th::TXT, stagger(enter, 0, 0.05, 0.4)),
        );
        w::text(
            ui,
            pos2(head.left(), head.top() + 31.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "custom.sub"),
            th::f(11.5),
            w::alpha(th::FAINT, stagger(enter, 1, 0.05, 0.4)),
        );

        let body = Rect::from_min_max(pos2(rect.left(), s.y), rect.max);
        let left_w = (body.width() - 20.0) * 0.52;
        let left = Rect::from_min_size(body.min, vec2(left_w, body.height()));
        let right = Rect::from_min_max(pos2(left.right() + 20.0, body.top()), body.max);

        self.custom_controls(ui, left, enter);
        self.custom_side(ui, right, enter);
    }

    fn custom_controls(&mut self, ui: &mut egui::Ui, rect: Rect, enter: f32) {
        let mut s = Stack::new(rect);

        // Resolution.
        let label = s.row(20.0);
        w::text(
            ui,
            pos2(label.left(), label.center().y),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "custom.resolution"),
            th::fb(12.0),
            w::alpha(th::DIM, stagger(enter, 2, 0.04, 0.4)),
        );
        s.gap(6.0);

        let row = s.row(46.0);
        let half = (row.width() - 12.0) * 0.5;
        let wr = Rect::from_min_size(row.min, vec2(half, row.height()));
        let hr = Rect::from_min_size(pos2(wr.right() + 12.0, row.top()), vec2(half, row.height()));
        if let Some(v) = w::stepper(
            ui,
            &mut self.motion,
            wr,
            "cw",
            self.custom.w,
            16,
            (320, 7680),
        ) {
            self.custom.w = v;
        }
        if let Some(v) = w::stepper(
            ui,
            &mut self.motion,
            hr,
            "chh",
            self.custom.h,
            16,
            (240, 4320),
        ) {
            self.custom.h = v;
        }
        s.gap(10.0);

        // Common stretched resolutions.
        let chips_rows = 2;
        let per_row = 5;
        let cw = (rect.width() - 6.0 * (per_row as f32 - 1.0)) / per_row as f32;
        for row_i in 0..chips_rows {
            let r = s.row(28.0);
            for col in 0..per_row {
                let idx = row_i * per_row + col;
                if idx >= COMMON_STRETCHED.len() {
                    break;
                }
                let (pw, ph) = COMMON_STRETCHED[idx];
                let chip = Rect::from_min_size(
                    pos2(r.left() + col as f32 * (cw + 6.0), r.top()),
                    vec2(cw, 26.0),
                );
                let selected = self.custom.w == pw && self.custom.h == ph;
                if w::chip(
                    ui,
                    &mut self.motion,
                    chip,
                    ("res", idx),
                    &format!("{pw}x{ph}"),
                    selected,
                    th::TEAL,
                ) {
                    self.custom.w = pw;
                    self.custom.h = ph;
                    self.custom.hz = 0;
                }
            }
            s.gap(6.0);
        }
        s.gap(10.0);

        // Refresh rate.
        let label = s.row(20.0);
        w::text(
            ui,
            pos2(label.left(), label.center().y),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "custom.refresh"),
            th::fb(12.0),
            w::alpha(th::DIM, 1.0),
        );
        s.gap(6.0);

        let rates = self
            .mon()
            .map(|m| m.rates_for(self.custom.w, self.custom.h))
            .unwrap_or_default();
        let r = s.row(30.0);
        let mut x = r.left();
        let auto = Rect::from_min_size(pos2(x, r.top()), vec2(58.0, 28.0));
        if w::chip(
            ui,
            &mut self.motion,
            auto,
            "hzauto",
            t(self.cfg.lang, "common.auto"),
            self.custom.hz == 0,
            th::AMBER,
        ) {
            self.custom.hz = 0;
        }
        x += 64.0;
        for (i, hz) in rates.iter().take(7).enumerate() {
            let cw = 54.0;
            let chip = Rect::from_min_size(pos2(x, r.top()), vec2(cw, 28.0));
            if w::chip(
                ui,
                &mut self.motion,
                chip,
                ("hz", i),
                &format!("{hz}"),
                self.custom.hz == *hz,
                th::AMBER,
            ) {
                self.custom.hz = *hz;
            }
            x += cw + 6.0;
        }
        if rates.is_empty() {
            w::text(
                ui,
                pos2(x, r.center().y),
                Align2::LEFT_CENTER,
                t(self.cfg.lang, "custom.unsupported"),
                th::f(11.0),
                th::AMBER,
            );
        }
        s.gap(16.0);

        // Scaling.
        let label = s.row(20.0);
        w::text(
            ui,
            pos2(label.left(), label.center().y),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "custom.scaling"),
            th::fb(12.0),
            w::alpha(th::DIM, 1.0),
        );
        s.gap(6.0);
        let seg = s.row(38.0);
        let modes = [
            Scaling::Stretched,
            Scaling::Aspect,
            Scaling::Centered,
            Scaling::Default,
        ];
        let labels: Vec<&str> = modes
            .iter()
            .map(|m| {
                t(
                    self.cfg.lang,
                    match m {
                        Scaling::Stretched => "scaling.stretched",
                        Scaling::Aspect => "scaling.aspect",
                        Scaling::Centered => "scaling.centered",
                        Scaling::Default => "scaling.default",
                    },
                )
            })
            .collect();
        let idx = modes
            .iter()
            .position(|m| *m == self.custom.scaling)
            .unwrap_or(0);
        if let Some(pick) = w::segmented(ui, &mut self.motion, seg, "scal", &labels, idx, th::RED) {
            self.custom.scaling = modes[pick];
        }
        s.gap(8.0);
        let note = s.row(18.0);
        w::text(
            ui,
            pos2(note.left(), note.center().y),
            Align2::LEFT_CENTER,
            t(
                self.cfg.lang,
                match self.custom.scaling {
                    Scaling::Stretched => "scaling.stretched.note",
                    Scaling::Aspect => "scaling.aspect.note",
                    Scaling::Centered => "scaling.centered.note",
                    Scaling::Default => "scaling.default.note",
                },
            ),
            th::f(11.0),
            th::FAINT,
        );
    }

    fn custom_side(&mut self, ui: &mut egui::Ui, rect: Rect, enter: f32) {
        let mut s = Stack::new(rect);
        let pv = s.row(246.0);
        let t_in = stagger(enter, 3, 0.05, 0.45);
        let pv = pv.translate(vec2(0.0, (1.0 - t_in) * 12.0));
        let native = self.native();
        let target = (self.custom.w, self.custom.h);
        let scaling = self.custom.scaling;
        let lang = self.cfg.lang;
        preview::panel(
            ui,
            &mut self.motion,
            pv,
            (native.w, native.h),
            target,
            scaling,
            lang,
        );
        s.gap(16.0);

        let apply = s.row(48.0);
        let can = !self.mons.is_empty();
        if w::primary_button(
            ui,
            &mut self.motion,
            apply,
            "custom.apply",
            t(self.cfg.lang, "home.apply"),
            can,
            self.busy,
        ) {
            let m = Mode::new(self.custom.w, self.custom.h, self.custom.hz);
            self.apply(m, scaling, false);
        }
        s.gap(10.0);

        let save = s.row(40.0);
        let field = Rect::from_min_size(save.min, vec2(save.width() - 150.0, 38.0));
        let btn = Rect::from_min_size(pos2(field.right() + 10.0, save.top()), vec2(140.0, 38.0));
        self.text_field(
            ui,
            field,
            "profilename",
            t(self.cfg.lang, "custom.name_hint"),
        );
        if w::ghost_button(
            ui,
            &mut self.motion,
            btn,
            "custom.save",
            t(self.cfg.lang, "custom.save"),
            Some(Icon::Bookmark),
            th::VIOLET,
            true,
        ) {
            self.save_profile();
        }
    }

    fn save_profile(&mut self) {
        let mut name = self.profile_name.trim().to_owned();
        if name.is_empty() {
            name = format!("{}x{}", self.custom.w, self.custom.h);
        }
        let hz = if self.custom.hz == 0 {
            self.mon()
                .map(|m| m.best_rate(self.custom.w, self.custom.h))
                .unwrap_or(0)
        } else {
            self.custom.hz
        };
        self.cfg.push_profile(Profile {
            name: name.clone(),
            mode: Mode::new(self.custom.w, self.custom.h, hz),
            scaling: self.custom.scaling,
            launch: false,
        });
        self.cfg.save();
        self.profile_name.clear();
        self.toast(
            format!("{} - {name}", t(self.cfg.lang, "custom.save")),
            Tone::Ok,
        );
    }

    /// A text field wearing the app's skin instead of egui's.
    fn text_field(&mut self, ui: &mut egui::Ui, rect: Rect, which: &str, hint: &str) {
        w::surface(ui, rect, 10.0, th::SURF, th::LINE_SOFT, 0.4);
        let inner = rect.shrink2(vec2(12.0, 8.0));
        let buf: &mut String = match which {
            "riot" => &mut self.riot_edit,
            _ => &mut self.profile_name,
        };
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.add(
                TextEdit::singleline(buf)
                    .frame(egui::Frame::NONE)
                    .hint_text(hint)
                    .font(th::f(12.5))
                    .desired_width(inner.width())
                    .margin(egui::Margin::ZERO),
            );
        });
    }

    // --------------------------------------------------------------- profiles

    pub fn page_profiles(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let enter = self.page_enter;
        let mut s = Stack::new(rect);
        let head = s.row(46.0);
        w::text(
            ui,
            pos2(head.left(), head.top() + 10.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "profiles.title"),
            th::fb(17.0),
            w::alpha(th::TXT, stagger(enter, 0, 0.05, 0.4)),
        );
        w::text(
            ui,
            pos2(head.left(), head.top() + 31.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "profiles.sub"),
            th::f(11.5),
            w::alpha(th::FAINT, stagger(enter, 1, 0.05, 0.4)),
        );

        let add = Rect::from_min_size(
            pos2(rect.right() - 230.0, rect.top() + 6.0),
            vec2(230.0, 36.0),
        );
        if w::ghost_button(
            ui,
            &mut self.motion,
            add,
            "profiles.add",
            t(self.cfg.lang, "profiles.add_current"),
            Some(Icon::Bookmark),
            th::VIOLET,
            true,
        ) {
            let cur = self.current();
            self.custom.w = cur.w;
            self.custom.h = cur.h;
            self.custom.hz = cur.hz;
            self.save_profile();
        }

        let list = Rect::from_min_max(pos2(rect.left(), s.y + 6.0), rect.max);
        let profiles = self.cfg.profiles.clone();
        if profiles.is_empty() {
            let empty = Rect::from_min_size(list.min, vec2(list.width(), 86.0));
            w::surface(ui, empty, 12.0, th::SURF, th::LINE_SOFT, 0.4);
            w::text(
                ui,
                empty.center(),
                Align2::CENTER_CENTER,
                t(self.cfg.lang, "profiles.empty"),
                th::f(12.0),
                th::FAINT,
            );
            return;
        }

        let mut apply_now: Option<(Mode, Scaling)> = None;
        let mut delete: Option<usize> = None;
        let row_h = 64.0;

        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let top = ui.max_rect().top();
                    let (_, area) = ui
                        .allocate_space(vec2(list.width(), profiles.len() as f32 * (row_h + 10.0)));
                    for (i, p) in profiles.iter().enumerate() {
                        let r = Rect::from_min_size(
                            pos2(area.left(), top + i as f32 * (row_h + 10.0)),
                            vec2(list.width(), row_h),
                        );
                        let t_in = stagger(enter, 2 + i, 0.04, 0.4);
                        let h = w::hit(ui, &mut self.motion, ("prof", i), r, true);
                        let rr = r.translate(vec2(0.0, (1.0 - t_in) * 10.0 - h.hover * 2.0));
                        w::surface(
                            ui,
                            rr,
                            12.0,
                            w::alpha(w::mix(th::SURF, th::SURF_HI, h.hover), t_in),
                            w::alpha(w::mix(th::LINE, th::VIOLET, h.hover * 0.6), t_in),
                            t_in,
                        );
                        w::text_clipped(
                            ui,
                            pos2(rr.left() + 18.0, rr.top() + 24.0),
                            Align2::LEFT_CENTER,
                            &p.name,
                            th::fb(13.5),
                            w::alpha(th::TXT, t_in),
                            rr.width() * 0.5,
                        );
                        w::text(
                            ui,
                            pos2(rr.left() + 18.0, rr.bottom() - 22.0),
                            Align2::LEFT_CENTER,
                            p.mode.label(),
                            th::f(11.5),
                            w::alpha(th::DIM, t_in),
                        );
                        let mode_w = w::text_width(ui, &p.mode.label(), th::f(11.5));
                        let badge = Rect::from_min_size(
                            pos2(rr.left() + 26.0 + mode_w, rr.bottom() - 31.0),
                            vec2(42.0, 18.0),
                        );
                        w::badge(
                            ui,
                            badge,
                            &p.mode.aspect_label(),
                            w::alpha(th::VIOLET, t_in),
                            false,
                        );

                        let del = Rect::from_min_size(
                            pos2(rr.right() - 52.0, rr.center().y - 16.0),
                            Vec2::splat(32.0),
                        );
                        let dh = w::hit(ui, &mut self.motion, ("del", i), del, true);
                        ui.painter().rect_filled(
                            del,
                            9.0,
                            w::alpha(w::mix(th::SURF_HI, th::RED, dh.hover), t_in * 0.9),
                        );
                        w::icon(
                            ui,
                            del.shrink(9.0),
                            Icon::Trash,
                            w::alpha(w::mix(th::DIM, Color32::WHITE, dh.hover), t_in),
                            1.5,
                        );
                        if dh.resp.clicked() {
                            delete = Some(i);
                        }

                        let go = Rect::from_min_size(
                            pos2(rr.right() - 160.0, rr.center().y - 16.0),
                            vec2(96.0, 32.0),
                        );
                        if w::ghost_button(
                            ui,
                            &mut self.motion,
                            go,
                            ("profiles.apply", i),
                            t(self.cfg.lang, "profiles.apply"),
                            Some(Icon::Play),
                            th::GREEN,
                            true,
                        ) {
                            apply_now = Some((p.mode, p.scaling));
                        }
                    }
                });
        });

        if let Some(i) = delete {
            self.cfg.profiles.remove(i);
            self.cfg.save();
            self.motion.forget(("prof", i));
        }
        if let Some((mode, scaling)) = apply_now {
            self.custom.w = mode.w;
            self.custom.h = mode.h;
            self.custom.hz = mode.hz;
            self.custom.scaling = scaling;
            self.apply(mode, scaling, false);
        }
    }

    // --------------------------------------------------------------- settings

    pub fn page_settings(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let enter = self.page_enter;
        let mut s = Stack::new(rect);
        let head = s.row(42.0);
        w::text(
            ui,
            pos2(head.left(), head.top() + 10.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "settings.title"),
            th::fb(17.0),
            w::alpha(th::TXT, stagger(enter, 0, 0.05, 0.4)),
        );

        let body = Rect::from_min_max(pos2(rect.left(), s.y), rect.max);
        let row_h = 56.0;
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let top = ui.max_rect().top();
                    let (_, area) = ui.allocate_space(vec2(body.width() - 10.0, 720.0));
                    let mut y = top;
                    let mut next = |h: f32| {
                        let r = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), h));
                        y += h + 8.0;
                        r
                    };

                    // Language.
                    let r = next(row_h);
                    self.setting_row(ui, r, "settings.language", "", false);
                    let seg = Rect::from_min_size(
                        pos2(r.right() - 184.0, r.center().y - 17.0),
                        vec2(184.0, 34.0),
                    );
                    let langs = [crate::i18n::Lang::En, crate::i18n::Lang::Th];
                    let labels: Vec<&str> = langs.iter().map(|l| l.label()).collect();
                    let idx = langs.iter().position(|l| *l == self.cfg.lang).unwrap_or(0);
                    if let Some(p) =
                        w::segmented(ui, &mut self.motion, seg, "lang", &labels, idx, th::TEAL)
                    {
                        self.cfg.lang = langs[p];
                        self.cfg.save();
                    }

                    // Toggles.
                    for (key, note, value) in [
                        (
                            "settings.scaling_write",
                            "settings.scaling_write.note",
                            self.cfg.write_scaling,
                        ),
                        (
                            "settings.restore",
                            "settings.restore.note",
                            self.cfg.restore_after_game,
                        ),
                        (
                            "settings.persist",
                            "settings.persist.note",
                            self.cfg.persist_mode,
                        ),
                        (
                            "settings.reduce_motion",
                            "settings.reduce_motion.note",
                            self.cfg.reduce_motion,
                        ),
                    ] {
                        let r = next(row_h);
                        self.setting_row(ui, r, key, note, false);
                        let tr = Rect::from_center_size(
                            pos2(r.right() - 30.0, r.center().y),
                            vec2(50.0, 30.0),
                        );
                        if w::toggle(ui, &mut self.motion, tr, key, value) {
                            match key {
                                "settings.scaling_write" => {
                                    self.cfg.write_scaling = !self.cfg.write_scaling;
                                }
                                "settings.restore" => {
                                    self.cfg.restore_after_game = !self.cfg.restore_after_game;
                                }
                                "settings.persist" => {
                                    self.cfg.persist_mode = !self.cfg.persist_mode;
                                }
                                _ => {
                                    self.cfg.reduce_motion = !self.cfg.reduce_motion;
                                    self.motion.reduce = self.cfg.reduce_motion;
                                }
                            }
                            self.cfg.save();
                        }
                    }

                    // Undo timer.
                    let r = next(row_h);
                    self.setting_row(
                        ui,
                        r,
                        "settings.auto_revert",
                        "settings.auto_revert.note",
                        false,
                    );
                    let st = Rect::from_min_size(
                        pos2(r.right() - 150.0, r.center().y - 19.0),
                        vec2(150.0, 38.0),
                    );
                    if let Some(v) = w::stepper(
                        ui,
                        &mut self.motion,
                        st,
                        "revert",
                        self.cfg.auto_revert_secs(),
                        5,
                        (5, 60),
                    ) {
                        self.cfg.auto_revert_secs = v;
                        self.cfg.save();
                    }

                    // Riot client path.
                    let r = next(72.0);
                    self.setting_row(ui, r, "settings.riot", "", true);
                    let field = Rect::from_min_size(
                        pos2(r.left(), r.top() + 32.0),
                        vec2(r.width() - 124.0, 34.0),
                    );
                    self.text_field(ui, field, "riot", "RiotClientServices.exe");
                    let det = Rect::from_min_size(
                        pos2(field.right() + 10.0, field.top()),
                        vec2(114.0, 34.0),
                    );
                    if w::ghost_button(
                        ui,
                        &mut self.motion,
                        det,
                        "settings.detect",
                        t(self.cfg.lang, "settings.riot.detect"),
                        Some(Icon::Bolt),
                        th::TEAL,
                        true,
                    ) {
                        match crate::sys::find_riot_client() {
                            Some(p) => {
                                self.riot_edit = p.to_string_lossy().to_string();
                                self.cfg.riot_path = self.riot_edit.clone();
                                self.cfg.save();
                                self.toast(self.riot_edit.clone(), Tone::Ok);
                            }
                            None => {
                                self.toast(t(self.cfg.lang, "settings.riot.missing"), Tone::Warn);
                            }
                        }
                    }
                    if self.cfg.riot_path != self.riot_edit {
                        self.cfg.riot_path = self.riot_edit.clone();
                        self.mark_dirty();
                    }

                    // Administrator.
                    let r = next(row_h);
                    let state = if self.elevated {
                        "settings.admin.yes"
                    } else {
                        "settings.admin.no"
                    };
                    self.setting_row(ui, r, "settings.admin", state, false);
                    if !self.elevated {
                        let btn = Rect::from_min_size(
                            pos2(r.right() - 214.0, r.center().y - 17.0),
                            vec2(214.0, 34.0),
                        );
                        if w::ghost_button(
                            ui,
                            &mut self.motion,
                            btn,
                            "settings.elevate",
                            t(self.cfg.lang, "settings.elevate"),
                            Some(Icon::Shield),
                            th::AMBER,
                            true,
                        ) {
                            self.elevate();
                        }
                    }

                    // How it works.
                    let r = next(136.0);
                    w::surface(ui, r, 12.0, th::SURF, th::LINE_SOFT, 0.4);
                    w::text(
                        ui,
                        pos2(r.left() + 16.0, r.top() + 20.0),
                        Align2::LEFT_CENTER,
                        t(self.cfg.lang, "settings.how"),
                        th::fb(12.5),
                        th::DIM,
                    );
                    for (i, key) in ["settings.how.1", "settings.how.2", "settings.how.3"]
                        .iter()
                        .enumerate()
                    {
                        let line = Rect::from_min_max(
                            pos2(r.left() + 16.0, r.top() + 36.0 + i as f32 * 32.0),
                            pos2(r.right() - 16.0, r.top() + 68.0 + i as f32 * 32.0),
                        );
                        ui.scope_builder(UiBuilder::new().max_rect(line), |ui| {
                            ui.style_mut().override_font_id = Some(th::f(11.0));
                            ui.style_mut().visuals.override_text_color = Some(th::FAINT);
                            ui.label(t(self.cfg.lang, key));
                        });
                    }
                });
        });
    }

    /// One settings row. `title_top` pins the title to the top edge for rows
    /// whose control sits underneath it rather than beside it.
    fn setting_row(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        key: &str,
        note: &str,
        title_top: bool,
    ) {
        w::surface(ui, rect, 12.0, th::SURF, th::LINE_SOFT, 0.35);
        let has_note = !note.is_empty();
        let y = if has_note || title_top {
            rect.top() + 20.0
        } else {
            rect.center().y
        };
        w::text(
            ui,
            pos2(rect.left() + 16.0, y),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, key),
            th::fb(12.5),
            th::TXT,
        );
        if has_note {
            w::text_clipped(
                ui,
                pos2(rect.left() + 16.0, rect.top() + 38.0),
                Align2::LEFT_CENTER,
                t(self.cfg.lang, note),
                th::f(10.8),
                th::FAINT,
                rect.width() - 220.0,
            );
        }
        // Row-wide hover tint, purely so the eye can follow the row to its control.
        let h = w::hit(ui, &mut self.motion, ("setrow", key), rect, false);
        if h.hover > 0.01 {
            ui.painter()
                .rect_filled(rect, 12.0, w::alpha(Color32::WHITE, 0.012 * h.hover));
        }
    }
}
