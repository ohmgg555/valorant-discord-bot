//! Settings, profiles and the undo state, as one JSON file.
//!
//! The file also carries the *undo* information (desktop baseline mode and the
//! previous registry scaling values) so a crash or a forced reboot still leaves
//! a way back to the user's original setup.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::sys::{Mode, Scaling, ScalingBackup};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub mode: Mode,
    pub scaling: Scaling,
    /// Start the game right after applying this profile.
    #[serde(default)]
    pub launch: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub reduce_motion: bool,
    /// `true` writes the mode to the registry (survives reboot). `false` keeps
    /// it for this session only, which is the safer default.
    pub persist_mode: bool,
    pub restore_after_game: bool,
    /// Write the Windows scaling value when applying. Needs elevation.
    pub write_scaling: bool,
    pub auto_revert_secs: u32,
    pub riot_path: String,
    pub profiles: Vec<Profile>,

    // --- undo state, not user-facing ---
    pub baseline: Option<Mode>,
    pub baseline_device: String,
    pub scaling_backup: Vec<ScalingBackup>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            reduce_motion: false,
            persist_mode: false,
            restore_after_game: true,
            write_scaling: true,
            auto_revert_secs: 15,
            riot_path: String::new(),
            profiles: Vec::new(),
            baseline: None,
            baseline_device: String::new(),
            scaling_backup: Vec::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Some(path) = config_file() else {
            return Self::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Best effort: a read-only disk must not stop the tool from working.
    pub fn save(&self) {
        let Some(path) = config_file() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn auto_revert_secs(&self) -> u32 {
        self.auto_revert_secs.clamp(5, 60)
    }

    /// Add or replace by name. Writing to disk is the caller's call, so this
    /// stays a pure data operation.
    pub fn push_profile(&mut self, profile: Profile) {
        if let Some(slot) = self.profiles.iter_mut().find(|p| p.name == profile.name) {
            *slot = profile;
        } else {
            self.profiles.push(profile);
        }
    }
}

pub fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("StretchLab"))
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(PathBuf::from))
            })
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|p| p.join("stretchlab"))
    }
}

fn config_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join("config.json"))
}

/// The presets on the home page. Height/width pairs that matter for VALORANT,
/// each with the reason a player would pick it.
pub struct Preset {
    pub key: &'static str,
    pub w: u32,
    pub h: u32,
    pub accent: PresetAccent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PresetAccent {
    Hot,
    Cool,
    Neutral,
}

pub const PRESETS: [Preset; 6] = [
    Preset {
        key: "classic",
        w: 1280,
        h: 960,
        accent: PresetAccent::Hot,
    },
    Preset {
        key: "sharp",
        w: 1440,
        h: 1080,
        accent: PresetAccent::Hot,
    },
    Preset {
        key: "max",
        w: 1024,
        h: 768,
        accent: PresetAccent::Cool,
    },
    Preset {
        key: "wide43",
        w: 1280,
        h: 1024,
        accent: PresetAccent::Cool,
    },
    Preset {
        key: "soft",
        w: 1680,
        h: 1050,
        accent: PresetAccent::Neutral,
    },
    Preset {
        key: "native",
        w: 0,
        h: 0,
        accent: PresetAccent::Neutral,
    },
];

/// Resolutions offered as quick chips on the custom page.
pub const COMMON_STRETCHED: [(u32, u32); 10] = [
    (1024, 768),
    (1152, 864),
    (1280, 960),
    (1280, 1024),
    (1400, 1050),
    (1440, 1080),
    (1600, 1200),
    (1680, 1050),
    (1768, 992),
    (1920, 1440),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_timer_stays_in_a_usable_range() {
        let mut s = Settings {
            auto_revert_secs: 0,
            ..Settings::default()
        };
        assert_eq!(s.auto_revert_secs(), 5);
        s.auto_revert_secs = 9000;
        assert_eq!(s.auto_revert_secs(), 60);
        s.auto_revert_secs = 15;
        assert_eq!(s.auto_revert_secs(), 15);
    }

    #[test]
    fn pushing_a_profile_replaces_one_of_the_same_name() {
        let mut s = Settings::default();
        let make = |hz| Profile {
            name: "scrim".into(),
            mode: Mode::new(1280, 960, hz),
            scaling: Scaling::Stretched,
            launch: false,
        };
        s.profiles.push(make(60));
        s.push_profile(make(240));
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].mode.hz, 240);
    }

    #[test]
    fn settings_survive_a_json_round_trip() {
        let mut s = Settings {
            lang: crate::i18n::Lang::Th,
            ..Settings::default()
        };
        s.profiles.push(Profile {
            name: "4:3".into(),
            mode: Mode::new(1440, 1080, 165),
            scaling: Scaling::Aspect,
            launch: true,
        });
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.lang, crate::i18n::Lang::Th);
        assert_eq!(back.profiles[0].mode, Mode::new(1440, 1080, 165));
        assert_eq!(back.profiles[0].scaling, Scaling::Aspect);
        assert!(back.profiles[0].launch);
    }
}
