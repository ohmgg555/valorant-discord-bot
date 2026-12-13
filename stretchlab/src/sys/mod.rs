//! Platform layer.
//!
//! Everything that touches the operating system lives behind these types so the
//! UI never sees a `HWND`. On Windows the real Win32 implementation is used; on
//! any other target a mock backend keeps the app runnable for UI work.
//!
//! Side effects, by function:
//!   `monitors`        - read only.
//!   `apply_mode`      - changes the active display mode (and the registry when
//!                       `persist`), reversible via `apply_mode`/`restore_registry_mode`.
//!   `set_scaling`     - writes HKLM, needs elevation, backed up by the caller.
//!   `launch_valorant` - spawns a detached process.

use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod display;
#[cfg(windows)]
mod elevate;
#[cfg(windows)]
mod game;
#[cfg(windows)]
mod scaling;

#[cfg(not(windows))]
mod mock;

/// One display mode. `hz == 0` means "driver default" and is never produced by
/// enumeration, only accepted as input.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub struct Mode {
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    #[serde(default = "default_bpp")]
    pub bpp: u32,
}

fn default_bpp() -> u32 {
    32
}

impl Mode {
    pub const fn new(w: u32, h: u32, hz: u32) -> Self {
        Self { w, h, hz, bpp: 32 }
    }

    /// Aspect ratio as a player would name it: 1680x1050 is "16:10", not "8:5",
    /// and 1366x768 is "16:9" rather than "683:384".
    pub fn aspect(&self) -> (u32, u32) {
        if self.h == 0 {
            return (16, 9);
        }
        const COMMON: [(u32, u32); 8] = [
            (4, 3),
            (5, 4),
            (3, 2),
            (16, 10),
            (16, 9),
            (21, 9),
            (32, 9),
            (1, 1),
        ];
        let ratio = self.w as f32 / self.h as f32;
        if let Some(found) = COMMON
            .iter()
            .find(|(a, b)| ((*a as f32 / *b as f32) - ratio).abs() < 0.006)
        {
            return *found;
        }

        fn gcd(a: u32, b: u32) -> u32 {
            if b == 0 {
                a.max(1)
            } else {
                gcd(b, a % b)
            }
        }
        let g = gcd(self.w, self.h);
        let (a, b) = (self.w / g, self.h / g);
        if a > 32 || b > 32 {
            // Unreadable fraction: fall back to the closest familiar ratio.
            return COMMON
                .iter()
                .min_by(|x, y| {
                    let dx = (x.0 as f32 / x.1 as f32 - ratio).abs();
                    let dy = (y.0 as f32 / y.1 as f32 - ratio).abs();
                    dx.total_cmp(&dy)
                })
                .copied()
                .unwrap_or((16, 9));
        }
        (a, b)
    }

    pub fn aspect_label(&self) -> String {
        let (a, b) = self.aspect();
        format!("{a}:{b}")
    }

    pub fn label(&self) -> String {
        format!("{}x{} @ {}Hz", self.w, self.h, self.hz)
    }

    pub fn pixels(&self) -> u64 {
        self.w as u64 * self.h as u64
    }
}

/// A desktop-attached display.
#[derive(Clone, Debug)]
pub struct Monitor {
    /// `\\.\DISPLAY1` - the name Win32 wants back.
    pub device: String,
    /// What the user recognises, e.g. "27GL850 (primary)".
    pub name: String,
    /// Only the Windows backend reads this, to sort the primary display first.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub primary: bool,
    pub current: Mode,
    /// Highest resolution the panel reports, at its best refresh rate.
    pub native: Mode,
    /// Deduplicated, sorted descending by pixels then refresh rate.
    pub modes: Vec<Mode>,
}

impl Monitor {
    /// Refresh rates available at exactly this resolution, descending.
    pub fn rates_for(&self, w: u32, h: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self
            .modes
            .iter()
            .filter(|m| m.w == w && m.h == h)
            .map(|m| m.hz)
            .collect();
        v.sort_unstable_by(|a, b| b.cmp(a));
        v.dedup();
        v
    }

    pub fn best_rate(&self, w: u32, h: u32) -> u32 {
        self.rates_for(w, h).first().copied().unwrap_or(60)
    }
}

/// Windows' own per-monitor scaling mode, stored under
/// `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Configuration`.
/// The numbers are Windows', not ours.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u32)]
pub enum Scaling {
    /// 1 - render 1:1 in the middle of the panel, black bars all round.
    Centered = 1,
    /// 2 - stretch to the full panel. This is what "true stretched" needs.
    Stretched = 2,
    /// 3 - scale up but keep the source aspect: pillarboxed 4:3.
    Aspect = 3,
    /// 4 - let the driver decide.
    Default = 4,
}

impl Scaling {
    pub fn from_u32(v: u32) -> Option<Self> {
        match v {
            1 => Some(Self::Centered),
            2 => Some(Self::Stretched),
            3 => Some(Self::Aspect),
            4 => Some(Self::Default),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Unknown,
}

impl Vendor {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Intel => "Intel",
            Self::Unknown => "GPU",
        }
    }
}

/// A `Scaling` value as it was found before we touched it, so it can be put back.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScalingBackup {
    pub path: String,
    pub previous: Option<u32>,
}

#[cfg(windows)]
pub use display::{apply_mode, monitors, restore_registry_mode, vendor};
#[cfg(windows)]
pub use elevate::{is_elevated, relaunch_elevated};
#[cfg(windows)]
pub use game::{find_riot_client, is_game_running, launch_valorant};
#[cfg(windows)]
pub use scaling::{read_scaling, restore_scaling, set_scaling};

#[cfg(not(windows))]
pub use mock::{
    apply_mode, find_riot_client, is_elevated, is_game_running, launch_valorant, monitors,
    read_scaling, relaunch_elevated, restore_registry_mode, restore_scaling, set_scaling, vendor,
};

/// Platform error, already phrased for a human.
pub type SysResult<T> = Result<T, SysError>;

#[derive(Clone, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum SysError {
    /// The operation needs an elevated process.
    NeedsAdmin,
    /// The driver refused the mode.
    Rejected(String),
    Other(String),
}

impl std::fmt::Display for SysError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NeedsAdmin => write!(f, "administrator rights required"),
            Self::Rejected(s) | Self::Other(s) => write!(f, "{s}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor() -> Monitor {
        Monitor {
            device: r"\\.\DISPLAY1".into(),
            name: "test".into(),
            primary: true,
            current: Mode::new(2560, 1440, 240),
            native: Mode::new(2560, 1440, 240),
            modes: vec![
                Mode::new(2560, 1440, 240),
                Mode::new(2560, 1440, 144),
                Mode::new(1280, 960, 240),
                Mode::new(1280, 960, 120),
                Mode::new(1280, 960, 60),
            ],
        }
    }

    #[test]
    fn aspect_uses_names_players_recognise() {
        assert_eq!(Mode::new(1280, 960, 0).aspect(), (4, 3));
        assert_eq!(Mode::new(1440, 1080, 0).aspect(), (4, 3));
        assert_eq!(Mode::new(1280, 1024, 0).aspect(), (5, 4));
        // 1680x1050 reduces to 8:5, which nobody calls it.
        assert_eq!(Mode::new(1680, 1050, 0).aspect(), (16, 10));
        assert_eq!(Mode::new(2560, 1440, 0).aspect(), (16, 9));
        // 1366x768 is 683:384 exactly; the closest familiar ratio wins.
        assert_eq!(Mode::new(1366, 768, 0).aspect(), (16, 9));
        assert_eq!(Mode::new(1024, 1024, 0).aspect(), (1, 1));
    }

    #[test]
    fn aspect_label_is_stable_for_odd_sizes() {
        assert_eq!(Mode::new(1768, 992, 0).aspect_label(), "16:9");
        assert_eq!(Mode::new(0, 0, 0).aspect_label(), "16:9");
    }

    #[test]
    fn rates_are_descending_and_deduped() {
        let m = monitor();
        assert_eq!(m.rates_for(1280, 960), vec![240, 120, 60]);
        assert_eq!(m.best_rate(1280, 960), 240);
        // An unknown resolution must not panic, and must not claim 0 Hz.
        assert!(m.rates_for(800, 600).is_empty());
        assert_eq!(m.best_rate(800, 600), 60);
    }

    #[test]
    fn scaling_round_trips_through_its_windows_value() {
        for s in [
            Scaling::Centered,
            Scaling::Stretched,
            Scaling::Aspect,
            Scaling::Default,
        ] {
            assert_eq!(Scaling::from_u32(s as u32), Some(s));
        }
        assert_eq!(Scaling::from_u32(0), None);
        assert_eq!(Scaling::from_u32(7), None);
    }
}
