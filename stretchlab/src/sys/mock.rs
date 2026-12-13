//! Non-Windows backend.
//!
//! Exists so the UI can be built, run and checked on a Linux or macOS dev box.
//! Nothing here touches a real display: every call either reports a fake 1440p
//! panel or refuses politely.

use std::path::PathBuf;
use std::sync::Mutex;

use super::{Mode, Monitor, Scaling, ScalingBackup, SysError, SysResult, Vendor};

static STATE: Mutex<Option<(Mode, Scaling)>> = Mutex::new(None);

fn mock_modes() -> Vec<Mode> {
    let res: [(u32, u32); 12] = [
        (2560, 1440),
        (1920, 1440),
        (1920, 1200),
        (1920, 1080),
        (1768, 992),
        (1680, 1050),
        (1600, 1200),
        (1440, 1080),
        (1280, 1024),
        (1280, 960),
        (1024, 768),
        (800, 600),
    ];
    let mut out = Vec::new();
    for (w, h) in res {
        for hz in [240, 165, 144, 120, 60] {
            out.push(Mode::new(w, h, hz));
        }
    }
    out.sort_unstable_by(|a, b| b.pixels().cmp(&a.pixels()).then(b.hz.cmp(&a.hz)));
    out
}

pub fn monitors() -> Vec<Monitor> {
    let modes = mock_modes();
    let current = STATE
        .lock()
        .ok()
        .and_then(|s| s.map(|(m, _)| m))
        .unwrap_or(Mode::new(2560, 1440, 240));
    vec![Monitor {
        device: r"\\.\DISPLAY1".into(),
        name: "MOCK 27\" 1440p  (primary)".into(),
        primary: true,
        current,
        native: modes[0],
        modes,
    }]
}

pub fn apply_mode(_device: &str, mode: Mode, _persist: bool) -> SysResult<()> {
    if let Ok(mut s) = STATE.lock() {
        let scaling = s.map(|(_, sc)| sc).unwrap_or(Scaling::Default);
        *s = Some((mode, scaling));
    }
    Ok(())
}

pub fn restore_registry_mode(_device: &str) -> SysResult<()> {
    if let Ok(mut s) = STATE.lock() {
        let scaling = s.map(|(_, sc)| sc).unwrap_or(Scaling::Default);
        *s = Some((Mode::new(2560, 1440, 240), scaling));
    }
    Ok(())
}

pub fn vendor() -> Vendor {
    Vendor::Unknown
}

pub fn read_scaling() -> Option<Scaling> {
    STATE.lock().ok().and_then(|s| s.map(|(_, sc)| sc))
}

pub fn set_scaling(mode: Scaling) -> SysResult<Vec<ScalingBackup>> {
    let previous = read_scaling().map(|s| s as u32);
    if let Ok(mut s) = STATE.lock() {
        let current = s.map(|(m, _)| m).unwrap_or(Mode::new(2560, 1440, 240));
        *s = Some((current, mode));
    }
    Ok(vec![ScalingBackup {
        path: "mock".into(),
        previous,
    }])
}

pub fn restore_scaling(backups: &[ScalingBackup]) -> SysResult<()> {
    let value = backups
        .first()
        .and_then(|b| b.previous)
        .and_then(Scaling::from_u32)
        .unwrap_or(Scaling::Default);
    set_scaling(value).map(|_| ())
}

pub fn is_elevated() -> bool {
    true
}

pub fn relaunch_elevated(_args: &str) -> SysResult<()> {
    Err(SysError::Other("elevation is Windows-only".into()))
}

pub fn find_riot_client() -> Option<PathBuf> {
    None
}

pub fn launch_valorant(_client: &PathBuf) -> SysResult<()> {
    Err(SysError::Other("the game launcher is Windows-only".into()))
}

pub fn is_game_running() -> bool {
    false
}
