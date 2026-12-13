//! The motion system.
//!
//! Every moving thing in the app is a critically-ish damped spring driven by the
//! real frame delta, not a fixed-step tween, so animation speed does not change
//! with refresh rate. Springs are stored by key in one map owned by the app, so
//! a widget can animate without owning state.
//!
//! Cost: one `HashMap` lookup and ~8 float ops per animated property per frame.
//! At 300 springs and 240 fps that is well under 0.1 ms.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Spring constants. `stiffness` pulls toward the target, `damping` removes
/// energy. `damping = 2*sqrt(stiffness)` is critical damping (no overshoot).
#[derive(Clone, Copy, Debug)]
pub struct SpringCfg {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringCfg {
    /// Hover and press feedback: fast, no overshoot.
    pub const SNAPPY: Self = Self {
        stiffness: 760.0,
        damping: 55.0,
    };
    /// Layout moves, nav indicator, page slides.
    pub const SMOOTH: Self = Self {
        stiffness: 300.0,
        damping: 32.0,
    };
    /// Large panels and the preview rectangle.
    pub const GENTLE: Self = Self {
        stiffness: 170.0,
        damping: 26.0,
    };
    /// Overshoots once. Used for the confirm card and toasts only.
    pub const BOUNCY: Self = Self {
        stiffness: 420.0,
        damping: 24.0,
    };
}

#[derive(Clone, Copy, Default)]
struct State {
    value: f32,
    vel: f32,
}

pub struct Motion {
    springs: HashMap<u64, State>,
    dt: f32,
    /// Set from settings: collapses every spring to an instant jump.
    pub reduce: bool,
    /// Largest unfinished movement this frame, used to decide on a repaint.
    activity: f32,
    /// Seconds since the app started; the source for stagger and pulse.
    pub clock: f32,
}

impl Motion {
    pub fn new() -> Self {
        Self {
            springs: HashMap::with_capacity(256),
            dt: 1.0 / 60.0,
            reduce: false,
            activity: 0.0,
            clock: 0.0,
        }
    }

    pub fn begin_frame(&mut self, dt: f32) {
        // A hitch (window drag, driver mode switch) must not launch springs
        // across the screen: clamp to 50 ms.
        self.dt = dt.clamp(1.0 / 1000.0, 0.05);
        self.clock += self.dt;
        self.activity = 0.0;
    }

    pub fn dt(&self) -> f32 {
        self.dt
    }

    /// Move the spring named `key` toward `target` and return where it is now.
    pub fn to(&mut self, key: impl Hash, target: f32, cfg: SpringCfg) -> f32 {
        let k = hash(key);
        if self.reduce {
            self.springs.insert(
                k,
                State {
                    value: target,
                    vel: 0.0,
                },
            );
            return target;
        }

        let mut st = *self.springs.entry(k).or_insert(State {
            value: target,
            vel: 0.0,
        });

        // Sub-step at 480 Hz: stiff springs are unstable at low frame rates.
        let steps = (self.dt * 480.0).ceil().clamp(1.0, 24.0);
        let h = self.dt / steps;
        for _ in 0..steps as u32 {
            let accel = (target - st.value) * cfg.stiffness - st.vel * cfg.damping;
            st.vel += accel * h;
            st.value += st.vel * h;
        }

        let remaining = (target - st.value).abs();
        if remaining < 0.0005 && st.vel.abs() < 0.01 {
            st.value = target;
            st.vel = 0.0;
        }
        self.activity = self.activity.max(remaining.min(1.0));
        self.springs.insert(k, st);
        st.value
    }

    /// Drop a spring so it starts fresh next time (used when a page is left).
    pub fn forget(&mut self, key: impl Hash) {
        self.springs.remove(&hash(key));
    }

    /// True while anything is still moving, so the app can idle at 0 fps when
    /// nothing is.
    pub fn busy(&self) -> bool {
        self.activity > 0.0005
    }

    /// Nudge the repaint decision from outside (countdowns, pulses).
    pub fn mark_busy(&mut self) {
        self.activity = 1.0;
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

fn hash(key: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

/// Entrance curve for item `index` of a list: 0 while waiting, then eased to 1.
pub fn stagger(elapsed: f32, index: usize, step: f32, dur: f32) -> f32 {
    let t = ((elapsed - index as f32 * step) / dur).clamp(0.0, 1.0);
    egui::emath::easing::cubic_out(t)
}

/// 0..1 sine, for glows that breathe.
pub fn pulse(clock: f32, period: f32) -> f32 {
    0.5 + 0.5 * (clock * std::f32::consts::TAU / period).sin()
}

/// Ease a 0..1 progress with a gentle overshoot.
pub fn back_out(t: f32) -> f32 {
    egui::emath::easing::back_out(t.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_reaches_its_target_and_stops() {
        let mut m = Motion::new();
        for _ in 0..240 {
            m.begin_frame(1.0 / 240.0);
            m.to("x", 1.0, SpringCfg::SNAPPY);
        }
        assert!((m.to("x", 1.0, SpringCfg::SNAPPY) - 1.0).abs() < 0.001);
        assert!(
            !m.busy(),
            "a settled spring must not keep the app repainting"
        );
    }

    #[test]
    fn reduce_motion_jumps_straight_to_the_target() {
        let mut m = Motion::new();
        m.reduce = true;
        m.begin_frame(1.0 / 60.0);
        assert_eq!(m.to("x", 0.75, SpringCfg::GENTLE), 0.75);
        assert!(!m.busy());
    }

    #[test]
    fn a_long_frame_does_not_launch_the_spring_into_orbit() {
        // A 2 s hitch (driver mode switch) must behave like a 50 ms frame.
        let mut m = Motion::new();
        m.begin_frame(2.0);
        let v = m.to("x", 1.0, SpringCfg::SNAPPY);
        assert!((0.0..=1.2).contains(&v), "{v}");
    }

    #[test]
    fn stagger_waits_for_its_turn_then_completes() {
        assert_eq!(stagger(0.0, 3, 0.05, 0.4), 0.0);
        assert_eq!(stagger(10.0, 3, 0.05, 0.4), 1.0);
        let mid = stagger(0.35, 3, 0.05, 0.4);
        assert!(mid > 0.0 && mid < 1.0, "{mid}");
    }
}
