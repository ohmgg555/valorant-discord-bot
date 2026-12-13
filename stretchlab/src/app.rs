//! Application state, the actions it can take, and the window chrome.
//!
//! Pages live in `ui::pages` as further `impl App` blocks.

use std::path::PathBuf;

use egui::{
    pos2, vec2, Align, Align2, Color32, Context, CursorIcon, Layout, Rect, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, ViewportCommand,
};

use crate::anim::{Motion, SpringCfg};
use crate::config::Settings;
use crate::i18n::t;
use crate::sys::{self, Mode, Monitor, Scaling, SysError, Vendor};
use crate::theme as th;
use crate::ui::widgets::{self as w, Icon};

pub const TITLE_H: f32 = 50.0;
pub const SIDE_W: f32 = 214.0;
pub const STATUS_H: f32 = 34.0;
/// Width of the invisible drag strip along each window edge.
const EDGE: f32 = 6.0;
/// How long a page entrance takes, worst case: last item's delay plus duration.
const ENTRANCE_SETTLE: f32 = 1.2;
const PAD: f32 = 22.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Custom,
    Profiles,
    Settings,
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Home, Page::Custom, Page::Profiles, Page::Settings];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Home => "nav.home",
            Self::Custom => "nav.custom",
            Self::Profiles => "nav.profiles",
            Self::Settings => "nav.settings",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::Monitor,
            Self::Custom => Icon::Sliders,
            Self::Profiles => Icon::Bookmark,
            Self::Settings => Icon::Gear,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Ok,
    Warn,
    Err,
}

impl Tone {
    pub fn color(self) -> Color32 {
        match self {
            Self::Info => th::DIM,
            Self::Ok => th::GREEN,
            Self::Warn => th::AMBER,
            Self::Err => th::RED,
        }
    }
}

pub struct Toast {
    pub text: String,
    pub tone: Tone,
    pub born: f32,
}

/// A mode change waiting for the user to say they can still see.
pub struct Pending {
    pub left: f32,
    pub total: f32,
    pub prev: Mode,
    pub applied: Mode,
    pub device: String,
}

/// Working state of the custom page.
pub struct Custom {
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    pub scaling: Scaling,
}

pub struct App {
    pub cfg: Settings,
    pub mons: Vec<Monitor>,
    pub sel: usize,
    pub page: Page,
    pub page_t: f32,
    pub page_enter: f32,
    pub motion: Motion,
    pub status: (String, Tone),
    pub toast: Option<Toast>,
    pub pending: Option<Pending>,
    pub busy: bool,
    pub elevated: bool,
    pub need_admin: bool,
    pub vendor: Vendor,
    pub scaling: Option<Scaling>,
    pub custom: Custom,
    pub profile_name: String,
    pub riot_edit: String,
    pub watching_game: bool,
    pub game_seen: bool,
    pub next_poll: f32,
    /// Give up watching for the game if it never appears (launcher closed,
    /// update pending, user changed their mind).
    pub watch_until: f32,
    /// Debounced config write: set to a future clock value by `mark_dirty`.
    pub save_at: Option<f32>,
    /// Window corner radius: 0 when the window has no transparency.
    pub shell_r: u8,
}

impl App {
    /// `transparent` reports whether the window really got an alpha channel;
    /// without one the rounded corners would render as black notches, so the
    /// shell is drawn square instead.
    pub fn new(cc: &eframe::CreationContext<'_>, transparent: bool) -> Self {
        th::install(&cc.egui_ctx);

        let cfg = Settings::load();
        let mons = sys::monitors();
        let scaling = sys::read_scaling();
        let elevated = sys::is_elevated();
        let vendor = sys::vendor();

        let first = mons.first();
        let custom = Custom {
            w: first.map_or(1280, |m| m.current.w),
            h: first.map_or(960, |m| m.current.h),
            hz: first.map_or(60, |m| m.current.hz),
            scaling: scaling.unwrap_or(Scaling::Stretched),
        };
        let riot_edit = if cfg.riot_path.is_empty() {
            sys::find_riot_client()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            cfg.riot_path.clone()
        };

        let mut motion = Motion::new();
        motion.reduce = cfg.reduce_motion;

        let status = if mons.is_empty() {
            (t(cfg.lang, "status.no_display").to_owned(), Tone::Err)
        } else {
            (t(cfg.lang, "status.ready").to_owned(), Tone::Info)
        };

        Self {
            cfg,
            mons,
            sel: 0,
            page: Page::Home,
            page_t: 0.0,
            page_enter: 0.0,
            motion,
            status,
            toast: None,
            pending: None,
            busy: false,
            elevated,
            need_admin: false,
            vendor,
            scaling,
            custom,
            profile_name: String::new(),
            riot_edit,
            watching_game: false,
            game_seen: false,
            next_poll: 0.0,
            watch_until: 0.0,
            save_at: None,
            shell_r: if transparent { th::WIN_R } else { 0 },
        }
    }

    // ----------------------------------------------------------------- helpers

    pub fn mon(&self) -> Option<&Monitor> {
        self.mons.get(self.sel)
    }

    pub fn native(&self) -> Mode {
        self.mon().map_or(Mode::new(1920, 1080, 60), |m| m.native)
    }

    pub fn current(&self) -> Mode {
        self.mon().map_or(Mode::new(1920, 1080, 60), |m| m.current)
    }

    pub fn goto(&mut self, page: Page) {
        if self.page != page {
            self.page = page;
            self.page_t = 0.0;
            self.page_enter = 0.0;
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, tone: Tone) {
        let text = text.into();
        self.status = (text.clone(), tone);
        self.toast = Some(Toast {
            text,
            tone,
            born: self.motion.clock,
        });
    }

    /// Queue a settings write ~0.8 s from now. Typing in a text field must not
    /// hit the disk on every frame.
    pub fn mark_dirty(&mut self) {
        self.save_at = Some(self.motion.clock + 0.8);
    }

    fn flush_dirty(&mut self) {
        if let Some(at) = self.save_at {
            if self.motion.clock >= at {
                self.save_at = None;
                self.cfg.save();
            }
        }
    }

    pub fn refresh(&mut self) {
        let device = self.mon().map(|m| m.device.clone());
        self.mons = sys::monitors();
        if let Some(d) = device {
            if let Some(i) = self.mons.iter().position(|m| m.device == d) {
                self.sel = i;
            }
        }
        self.sel = self.sel.min(self.mons.len().saturating_sub(1));
        self.scaling = sys::read_scaling();
    }

    // ----------------------------------------------------------------- actions

    /// Apply `mode` (and, when allowed, `scaling`) to the selected display.
    ///
    /// A successful change starts the confirm countdown unless it is a return to
    /// the baseline mode, because that is already the known-good state.
    pub fn apply(&mut self, mode: Mode, scaling: Scaling, launch: bool) {
        let Some(mon) = self.mon().cloned() else {
            self.toast(t(self.cfg.lang, "status.no_display"), Tone::Err);
            return;
        };

        let mut mode = mode;
        if mode.w == 0 || mode.h == 0 {
            mode = mon.native;
        }
        if mode.hz == 0 {
            mode.hz = mon.best_rate(mode.w, mode.h);
        }

        if self.cfg.baseline.is_none() {
            self.cfg.baseline = Some(mon.current);
            self.cfg.baseline_device = mon.device.clone();
        }

        // Scaling goes first: the mode change makes the driver re-read it.
        if self.cfg.write_scaling && self.scaling != Some(scaling) {
            match sys::set_scaling(scaling) {
                Ok(backup) => {
                    if self.cfg.scaling_backup.is_empty() {
                        self.cfg.scaling_backup = backup;
                    }
                    self.scaling = Some(scaling);
                    self.need_admin = false;
                }
                Err(SysError::NeedsAdmin) => {
                    self.need_admin = true;
                    self.toast(t(self.cfg.lang, "status.needs_admin"), Tone::Warn);
                }
                Err(e) => self.toast(e.to_string(), Tone::Warn),
            }
        }

        match sys::apply_mode(&mon.device, mode, self.cfg.persist_mode) {
            Ok(()) => {
                self.refresh();
                let back_to_known_good = Some(mode) == self.cfg.baseline;
                if !back_to_known_good {
                    let secs = self.cfg.auto_revert_secs() as f32;
                    self.pending = Some(Pending {
                        left: secs,
                        total: secs,
                        prev: mon.current,
                        applied: mode,
                        device: mon.device.clone(),
                    });
                }
                let msg = format!("{} - {}", t(self.cfg.lang, "status.applied"), mode.label());
                self.toast(msg, Tone::Ok);
            }
            Err(e) => {
                let msg = format!("{} - {e}", t(self.cfg.lang, "status.failed"));
                self.toast(msg, Tone::Err);
            }
        }

        self.cfg.save();
        if launch {
            self.launch_game();
        }
    }

    /// Accept the pending change.
    pub fn keep(&mut self) {
        self.pending = None;
        self.toast(t(self.cfg.lang, "status.kept"), Tone::Ok);
    }

    /// Undo the pending change: exactly one step back, to the mode that was
    /// running when it was applied.
    pub fn revert(&mut self) {
        if let Some(p) = self.pending.take() {
            let _ = sys::apply_mode(&p.device, p.prev, self.cfg.persist_mode);
            self.refresh();
            self.toast(t(self.cfg.lang, "status.reverted"), Tone::Info);
        }
    }

    /// Full undo: baseline mode and the registry scaling values we found.
    pub fn restore_everything(&mut self) {
        self.pending = None;
        // The baseline belongs to the display it was taken from, which is not
        // necessarily the one selected right now.
        let device = if self.cfg.baseline_device.is_empty() {
            self.mon().map(|m| m.device.clone()).unwrap_or_default()
        } else {
            self.cfg.baseline_device.clone()
        };
        let target = self.cfg.baseline.unwrap_or_else(|| self.native());
        let mode_res = if self.cfg.persist_mode {
            sys::apply_mode(&device, target, true)
        } else {
            // Session-only changes never touched the registry, so the mode
            // stored there is still the user's own: the cleanest way back.
            sys::restore_registry_mode(&device).or_else(|_| sys::apply_mode(&device, target, false))
        };

        if !self.cfg.scaling_backup.is_empty() {
            match sys::restore_scaling(&self.cfg.scaling_backup) {
                Ok(()) => self.cfg.scaling_backup.clear(),
                Err(SysError::NeedsAdmin) => self.need_admin = true,
                Err(_) => {}
            }
        }
        self.refresh();
        match mode_res {
            Ok(()) => self.toast(t(self.cfg.lang, "status.reverted"), Tone::Ok),
            Err(e) => self.toast(
                format!("{} - {e}", t(self.cfg.lang, "status.failed")),
                Tone::Err,
            ),
        }
        self.cfg.save();
    }

    pub fn launch_game(&mut self) {
        let path = if self.cfg.riot_path.trim().is_empty() {
            sys::find_riot_client()
        } else {
            Some(PathBuf::from(self.cfg.riot_path.trim()))
        };
        match path {
            Some(p) => match sys::launch_valorant(&p) {
                Ok(()) => {
                    self.watching_game = true;
                    self.game_seen = false;
                    self.next_poll = self.motion.clock + 3.0;
                    // Patching and the launcher's own login can take a while.
                    self.watch_until = self.motion.clock + 15.0 * 60.0;
                    self.toast(t(self.cfg.lang, "status.launching"), Tone::Info);
                }
                Err(e) => self.toast(e.to_string(), Tone::Err),
            },
            None => self.toast(t(self.cfg.lang, "settings.riot.missing"), Tone::Warn),
        }
    }

    pub fn elevate(&mut self) {
        // Anything still queued for a debounced write would be lost on exit.
        self.cfg.save();
        self.save_at = None;
        match sys::relaunch_elevated("") {
            Ok(()) => std::process::exit(0),
            Err(e) => self.toast(e.to_string(), Tone::Warn),
        }
    }

    // ------------------------------------------------------------------- ticks

    fn tick_pending(&mut self, dt: f32) {
        let expired = match self.pending.as_mut() {
            Some(p) => {
                p.left -= dt;
                p.left <= 0.0
            }
            None => false,
        };
        if expired {
            self.revert();
        }
    }

    /// Poll for the game process twice a second at most; restore the desktop
    /// when it goes away.
    fn tick_game(&mut self) {
        if !self.watching_game || self.motion.clock < self.next_poll {
            return;
        }
        self.next_poll = self.motion.clock + 1.5;
        let running = sys::is_game_running();
        if !running && !self.game_seen && self.motion.clock > self.watch_until {
            // It never started; stop polling rather than poll for the session.
            self.watching_game = false;
            return;
        }
        if running && !self.game_seen {
            self.game_seen = true;
            self.toast(t(self.cfg.lang, "status.game_running"), Tone::Info);
        } else if !running && self.game_seen {
            self.watching_game = false;
            self.game_seen = false;
            if self.cfg.restore_after_game {
                self.restore_everything();
            }
            self.toast(t(self.cfg.lang, "status.game_closed"), Tone::Ok);
        }
    }

    // ------------------------------------------------------------------ chrome

    fn window_shell(&mut self, ui: &Ui, full: Rect) {
        ui.painter().rect_filled(full, self.shell_r, th::BG);
        // One soft highlight across the top so the window has an edge in dark mode.
        w::grad_rect(
            ui,
            Rect::from_min_size(full.min, vec2(full.width(), 120.0)),
            self.shell_r as f32,
            w::alpha(Color32::WHITE, 0.030),
            w::alpha(Color32::WHITE, 0.0),
            true,
        );
        ui.painter().rect_stroke(
            full,
            self.shell_r,
            Stroke::new(1.0, th::LINE),
            StrokeKind::Inside,
        );
    }

    fn titlebar(&mut self, ui: &mut Ui, full: Rect) {
        let bar = Rect::from_min_size(full.min, vec2(full.width(), TITLE_H));

        // Logo mark.
        let mark =
            Rect::from_min_size(pos2(bar.left() + 18.0, bar.top() + 13.0), Vec2::splat(24.0));
        w::grad_rect(
            ui,
            mark,
            7.0,
            th::RED,
            Color32::from_rgb(0xC0, 0x2A, 0x45),
            true,
        );
        w::icon(ui, mark.shrink(5.0), Icon::Stretch, Color32::WHITE, 1.7);

        w::text(
            ui,
            pos2(mark.right() + 11.0, bar.center().y - 6.0),
            Align2::LEFT_CENTER,
            "StretchLab",
            th::fb(14.5),
            th::TXT,
        );
        w::text(
            ui,
            pos2(mark.right() + 11.0, bar.center().y + 8.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "tagline"),
            th::f(10.5),
            th::FAINT,
        );

        // Window buttons.
        let mut x = bar.right() - 16.0;
        for (i, which) in [Icon::Cross, Icon::Minus].into_iter().enumerate() {
            let r = Rect::from_center_size(pos2(x - 14.0, bar.center().y), Vec2::splat(28.0));
            let h = w::hit(ui, &mut self.motion, ("winbtn", i), r, true);
            let danger = which == Icon::Cross;
            let fill = if danger {
                w::mix(th::SURF_HI, th::RED, h.hover)
            } else {
                w::alpha(th::SURF_HI, h.hover)
            };
            ui.painter().rect_filled(r, 8.0, fill);
            w::icon(
                ui,
                r.shrink(9.0),
                which,
                w::mix(th::DIM, Color32::WHITE, h.hover),
                1.6,
            );
            if h.resp.clicked() {
                if danger {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                } else {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            }
            x -= 34.0;
        }

        // Everything left of the buttons drags the window.
        let drag_zone = Rect::from_min_max(bar.min, pos2(x - 6.0, bar.bottom()));
        let drag = ui.interact(
            drag_zone,
            ui.make_persistent_id("titledrag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }

        ui.painter().line_segment(
            [
                pos2(bar.left() + 1.0, bar.bottom()),
                pos2(bar.right() - 1.0, bar.bottom()),
            ],
            Stroke::new(1.0, th::LINE_SOFT),
        );
    }

    fn sidebar(&mut self, ui: &mut Ui, full: Rect) {
        let rect = Rect::from_min_max(
            pos2(full.left(), full.top() + TITLE_H),
            pos2(full.left() + SIDE_W, full.bottom() - STATUS_H),
        );
        ui.painter()
            .rect_filled(rect, 0.0, w::alpha(Color32::BLACK, 0.35));
        ui.painter().line_segment(
            [
                pos2(rect.right(), rect.top()),
                pos2(rect.right(), rect.bottom()),
            ],
            Stroke::new(1.0, th::LINE_SOFT),
        );

        let item_h = 42.0;
        let gap = 6.0;
        let first_y = rect.top() + 16.0;

        // The sliding marker, driven by one spring over the item index.
        let pos_idx = self
            .motion
            .to("nav.pos", self.page.index() as f32, SpringCfg::SMOOTH);
        let marker_y = first_y + pos_idx * (item_h + gap);
        let marker = Rect::from_min_size(
            pos2(rect.left() + 10.0, marker_y + 11.0),
            vec2(3.0, item_h - 22.0),
        );
        w::glow(ui, marker, 2.0, th::RED, 0.9);
        ui.painter().rect_filled(marker, 2.0, th::RED);

        let mut target = None;
        for (i, page) in Page::ALL.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(rect.left() + 12.0, first_y + i as f32 * (item_h + gap)),
                vec2(rect.width() - 24.0, item_h),
            );
            let label = t(self.cfg.lang, page.key());
            if w::nav_item(
                ui,
                &mut self.motion,
                r,
                label,
                page.icon(),
                *page == self.page,
            ) {
                target = Some(*page);
            }
        }
        if let Some(p) = target {
            self.goto(p);
        }

        // Driver hint block, pinned to the bottom of the rail.
        let tip_key = match self.vendor {
            Vendor::Nvidia => "tip.nvidia",
            Vendor::Amd => "tip.amd",
            Vendor::Intel => "tip.intel",
            Vendor::Unknown => "tip.unknown",
        };
        let tip = Rect::from_min_max(
            pos2(rect.left() + 12.0, rect.bottom() - 146.0),
            pos2(rect.right() - 12.0, rect.bottom() - 16.0),
        );
        w::surface(ui, tip, 10.0, th::SURF, th::LINE_SOFT, 0.4);
        w::icon(
            ui,
            Rect::from_min_size(pos2(tip.left() + 12.0, tip.top() + 12.0), Vec2::splat(15.0)),
            Icon::Bolt,
            th::AMBER,
            1.5,
        );
        w::text(
            ui,
            pos2(tip.left() + 34.0, tip.top() + 19.0),
            Align2::LEFT_CENTER,
            self.vendor.label(),
            th::fb(11.5),
            th::AMBER,
        );
        let body = Rect::from_min_max(
            pos2(tip.left() + 12.0, tip.top() + 34.0),
            tip.max - vec2(12.0, 10.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.style_mut().override_font_id = Some(th::f(10.8));
            ui.style_mut().visuals.override_text_color = Some(th::FAINT);
            ui.label(t(self.cfg.lang, tip_key));
        });
    }

    fn status_bar(&mut self, ui: &mut Ui, full: Rect) {
        let rect = Rect::from_min_max(
            pos2(full.left(), full.bottom() - STATUS_H),
            pos2(full.right(), full.bottom()),
        );
        ui.painter()
            .rect_filled(rect, 0.0, w::alpha(Color32::BLACK, 0.35));
        ui.painter().line_segment(
            [
                pos2(rect.left() + 1.0, rect.top()),
                pos2(rect.right() - 1.0, rect.top()),
            ],
            Stroke::new(1.0, th::LINE_SOFT),
        );

        let (text, tone) = (self.status.0.clone(), self.status.1);
        let dot = pos2(rect.left() + 20.0, rect.center().y);
        let beat = 0.6 + 0.4 * crate::anim::pulse(self.motion.clock, 2.2);
        w::glow(
            ui,
            Rect::from_center_size(dot, Vec2::splat(6.0)),
            3.0,
            tone.color(),
            beat * 0.8,
        );
        ui.painter().circle_filled(dot, 3.5, tone.color());
        w::text_clipped(
            ui,
            pos2(dot.x + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            &text,
            th::f(11.5),
            w::mix(th::DIM, tone.color(), 0.55),
            rect.width() - 260.0,
        );

        let mut x = rect.right() - 18.0;
        w::text(
            ui,
            pos2(x, rect.center().y),
            Align2::RIGHT_CENTER,
            format!("v{}", env!("CARGO_PKG_VERSION")),
            th::f(11.0),
            th::FAINT,
        );
        x -= 46.0;
        if self.elevated {
            let b = Rect::from_min_size(pos2(x - 52.0, rect.center().y - 8.0), vec2(52.0, 16.0));
            w::badge(
                ui,
                b,
                t(self.cfg.lang, "common.admin_badge"),
                th::GREEN,
                false,
            );
            x -= 62.0;
        }
        w::text(
            ui,
            pos2(x, rect.center().y),
            Align2::RIGHT_CENTER,
            self.vendor.label(),
            th::f(11.0),
            th::FAINT,
        );
    }

    /// The confirm card. Modal: the page behind it is drawn disabled.
    fn confirm_overlay(&mut self, ui: &mut Ui, full: Rect) {
        let active = self.pending.is_some();
        let t_open = self
            .motion
            .to("overlay", active as u8 as f32, SpringCfg::BOUNCY);
        if t_open < 0.002 {
            return;
        }
        let Some((left, total, applied)) = self
            .pending
            .as_ref()
            .map(|p| (p.left, p.total, p.applied))
            .or_else(|| {
                // Keep the card on screen while it animates out.
                (t_open > 0.01).then_some((0.0, 1.0, Mode::default()))
            })
        else {
            return;
        };

        ui.painter()
            .rect_filled(full, self.shell_r, w::alpha(Color32::BLACK, 0.62 * t_open));

        let card_w = 430.0;
        let card_h = 190.0;
        let scale = 0.94 + 0.06 * t_open;
        let card = Rect::from_center_size(
            full.center() + vec2(0.0, (1.0 - t_open) * 14.0),
            vec2(card_w * scale, card_h * scale),
        );
        w::glow(ui, card, 16.0, th::RED, 0.45 * t_open);
        w::surface(ui, card, 16.0, th::SURF_HI, th::LINE, 0.8);

        // Countdown ring with the remaining seconds inside.
        let ring_c = pos2(card.left() + 62.0, card.top() + 60.0);
        let frac = (left / total.max(0.001)).clamp(0.0, 1.0);
        w::ring(ui, ring_c, 26.0, frac, 4.0, th::RED);
        w::text(
            ui,
            ring_c,
            Align2::CENTER_CENTER,
            format!("{}", left.ceil().max(0.0) as i32),
            th::fb(19.0),
            th::TXT,
        );

        let tx = card.left() + 104.0;
        w::text(
            ui,
            pos2(tx, card.top() + 46.0),
            Align2::LEFT_CENTER,
            t(self.cfg.lang, "home.keep_title"),
            th::fb(16.0),
            th::TXT,
        );
        w::text(
            ui,
            pos2(tx, card.top() + 70.0),
            Align2::LEFT_CENTER,
            format!("{} {}", t(self.cfg.lang, "home.keep_body"), applied.label()),
            th::f(12.0),
            th::DIM,
        );

        let btn_y = card.bottom() - 56.0;
        let keep = Rect::from_min_size(pos2(card.left() + 24.0, btn_y), vec2(190.0, 40.0));
        let undo = Rect::from_min_size(pos2(card.right() - 214.0, btn_y), vec2(190.0, 40.0));
        let keep_hit = w::primary_button(
            ui,
            &mut self.motion,
            keep,
            "overlay.keep",
            t(self.cfg.lang, "home.keep"),
            active,
            false,
        );
        let undo_hit = w::ghost_button(
            ui,
            &mut self.motion,
            undo,
            "overlay.undo",
            t(self.cfg.lang, "home.revert"),
            Some(Icon::Cross),
            th::DIM,
            active,
        );
        if active {
            if keep_hit {
                self.keep();
            } else if undo_hit {
                self.revert();
            }
        }
        self.motion.mark_busy();
    }

    fn toast_layer(&mut self, ui: &mut Ui, full: Rect) {
        const LIFE: f32 = 3.4;
        let Some(toast) = self.toast.as_ref() else {
            return;
        };
        let age = self.motion.clock - toast.born;
        if age > LIFE {
            self.toast = None;
            return;
        }
        let fade_in = (age / 0.22).clamp(0.0, 1.0);
        let fade_out = ((LIFE - age) / 0.35).clamp(0.0, 1.0);
        let a = crate::anim::back_out(fade_in) * fade_out;

        let text = toast.text.clone();
        let tone = toast.tone;
        let font = th::f(12.5);
        let galley = ui
            .painter()
            .layout_no_wrap(text.clone(), font.clone(), th::TXT);
        let wdt = (galley.rect.width() + 62.0).min(full.width() - 80.0);
        let rect = Rect::from_min_size(
            pos2(
                full.center().x - wdt * 0.5,
                full.bottom() - STATUS_H - 26.0 - 40.0 * a,
            ),
            vec2(wdt, 40.0),
        );
        w::glow(ui, rect, 10.0, tone.color(), 0.35 * a);
        ui.painter()
            .rect_filled(rect, 10.0, w::alpha(th::SURF_HI, 0.97 * a));
        ui.painter().rect_stroke(
            rect,
            10.0,
            Stroke::new(1.0, w::alpha(tone.color(), 0.55 * a)),
            StrokeKind::Inside,
        );
        let ic =
            Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(15.0));
        w::icon(
            ui,
            ic,
            match tone {
                Tone::Ok => Icon::Check,
                Tone::Err => Icon::Cross,
                Tone::Warn => Icon::Shield,
                Tone::Info => Icon::Bolt,
            },
            w::alpha(tone.color(), a),
            1.7,
        );
        w::text(
            ui,
            pos2(rect.left() + 40.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font,
            w::alpha(th::TXT, a),
        );
        self.motion.mark_busy();
    }

    /// Edge strips that start a native resize, so an undecorated window still
    /// behaves like a window.
    fn resize_edges(&mut self, ui: &mut Ui, full: Rect) {
        use egui::viewport::ResizeDirection as D;
        let zones: [(Rect, D, CursorIcon); 8] = [
            (
                Rect::from_min_max(full.min, pos2(full.right(), full.top() + EDGE)),
                D::North,
                CursorIcon::ResizeNorth,
            ),
            (
                Rect::from_min_max(pos2(full.left(), full.bottom() - EDGE), full.max),
                D::South,
                CursorIcon::ResizeSouth,
            ),
            (
                Rect::from_min_max(full.min, pos2(full.left() + EDGE, full.bottom())),
                D::West,
                CursorIcon::ResizeWest,
            ),
            (
                Rect::from_min_max(pos2(full.right() - EDGE, full.top()), full.max),
                D::East,
                CursorIcon::ResizeEast,
            ),
            (
                Rect::from_min_size(full.min, Vec2::splat(EDGE * 2.0)),
                D::NorthWest,
                CursorIcon::ResizeNorthWest,
            ),
            (
                Rect::from_min_size(
                    pos2(full.right() - EDGE * 2.0, full.top()),
                    Vec2::splat(EDGE * 2.0),
                ),
                D::NorthEast,
                CursorIcon::ResizeNorthEast,
            ),
            (
                Rect::from_min_size(
                    pos2(full.left(), full.bottom() - EDGE * 2.0),
                    Vec2::splat(EDGE * 2.0),
                ),
                D::SouthWest,
                CursorIcon::ResizeSouthWest,
            ),
            (
                Rect::from_min_size(full.max - Vec2::splat(EDGE * 2.0), Vec2::splat(EDGE * 2.0)),
                D::SouthEast,
                CursorIcon::ResizeSouthEast,
            ),
        ];
        for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
            let r = ui.interact(
                zone,
                ui.make_persistent_id(("resize", i)),
                Sense::click_and_drag(),
            );
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(cursor);
            }
            if r.drag_started() {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.shell_r > 0 {
            // Transparent, so the rounded window corners are real corners.
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let c = th::BG;
            [
                c.r() as f32 / 255.0,
                c.g() as f32 / 255.0,
                c.b() as f32 / 255.0,
                1.0,
            ]
        }
    }

    /// Per-frame work that paints nothing: clocks, the undo countdown, the game
    /// watcher, and the repaint decision.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // Springs are driven during `ui`, so their activity has to be read
        // before `begin_frame` clears it for the new frame.
        let springs_moving = self.motion.busy();

        let dt = ctx.input(|i| i.stable_dt);
        self.motion.reduce = self.cfg.reduce_motion;
        self.motion.begin_frame(dt);
        let dt = self.motion.dt();

        self.tick_pending(dt);
        self.tick_game();
        self.flush_dirty();
        self.page_t = (self.page_t + dt / 0.26).min(1.0);
        self.page_enter += dt;

        // Anything that moves without a spring behind it has to be named here,
        // or it freezes the moment the window loses focus.
        let animating = springs_moving
            || self.save_at.is_some()
            || self.page_t < 1.0
            || self.page_enter < ENTRANCE_SETTLE
            || self.pending.is_some()
            || self.toast.is_some();

        // A focused window keeps its breathing accent alive; an unfocused idle
        // one stops repainting entirely and costs nothing.
        let focused = ctx.input(|i| i.focused);
        if animating || (focused && !self.cfg.reduce_motion) {
            ctx.request_repaint();
        } else if self.watching_game {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let full = ui.max_rect();
        self.window_shell(ui, full);
        self.resize_edges(ui, full);
        self.titlebar(ui, full);
        self.sidebar(ui, full);
        self.status_bar(ui, full);

        let content = Rect::from_min_max(
            pos2(full.left() + SIDE_W + PAD, full.top() + TITLE_H + PAD - 4.0),
            pos2(full.right() - PAD, full.bottom() - STATUS_H - PAD + 6.0),
        );
        let ease = egui::emath::easing::cubic_out(self.page_t);
        let shifted = content.translate(vec2((1.0 - ease) * 22.0, 0.0));

        let mut builder = UiBuilder::new()
            .max_rect(shifted)
            .layout(Layout::top_down(Align::Min));
        if self.pending.is_some() {
            // Modal: the page behind the confirm card must not be clickable.
            builder = builder.disabled();
        }
        ui.scope_builder(builder, |ui| {
            ui.multiply_opacity(ease.max(0.02));
            ui.set_clip_rect(content.expand(PAD));
            match self.page {
                Page::Home => self.page_home(ui, shifted),
                Page::Custom => self.page_custom(ui, shifted),
                Page::Profiles => self.page_profiles(ui, shifted),
                Page::Settings => self.page_settings(ui, shifted),
            }
        });

        self.confirm_overlay(ui, full);
        self.toast_layer(ui, full);
    }
}
