//! Display enumeration and mode switching through GDI.
//!
//! `ChangeDisplaySettingsExW` is the only documented way to set a mode that both
//! the desktop and a fullscreen D3D swapchain agree on, which is what VALORANT
//! needs to pick the stretched mode up.

use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsExW, CDS_FULLSCREEN,
    CDS_TEST, CDS_TYPE, CDS_UPDATEREGISTRY, DEVMODEW, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_MIRRORING_DRIVER,
    DISPLAY_DEVICE_PRIMARY_DEVICE, DISP_CHANGE_BADDUALVIEW, DISP_CHANGE_BADFLAGS,
    DISP_CHANGE_BADMODE, DISP_CHANGE_BADPARAM, DISP_CHANGE_FAILED, DISP_CHANGE_NOTUPDATED,
    DISP_CHANGE_RESTART, DISP_CHANGE_SUCCESSFUL, DM_BITSPERPEL, DM_DISPLAYFREQUENCY, DM_PELSHEIGHT,
    DM_PELSWIDTH, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE,
};

use super::{Mode, Monitor, SysError, SysResult, Vendor};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn blank_device() -> DISPLAY_DEVICEW {
    DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    }
}

fn blank_devmode() -> DEVMODEW {
    DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    }
}

/// Every adapter Windows reports, in enumeration order.
fn adapters() -> Vec<DISPLAY_DEVICEW> {
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        let mut dev = blank_device();
        let ok = unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut dev, 0) };
        if !ok.as_bool() {
            break;
        }
        index += 1;
        out.push(dev);
        if index > 64 {
            break; // defensive: never spin on a broken driver
        }
    }
    out
}

/// Monitor name as the user sees it on the box, e.g. "LG ULTRAGEAR".
fn friendly_name(device: &str, fallback_index: usize) -> String {
    let dev_w = wide(device);
    let mut mon = blank_device();
    let ok = unsafe { EnumDisplayDevicesW(PCWSTR(dev_w.as_ptr()), 0, &mut mon, 0) };
    if ok.as_bool() {
        let name = from_wide(&mon.DeviceString);
        if !name.trim().is_empty() {
            return name;
        }
    }
    format!("Display {}", fallback_index + 1)
}

fn read_current(device: &str) -> Option<Mode> {
    let dev_w = wide(device);
    let mut dm = blank_devmode();
    let ok = unsafe {
        EnumDisplaySettingsExW(
            PCWSTR(dev_w.as_ptr()),
            ENUM_CURRENT_SETTINGS,
            &mut dm,
            Default::default(),
        )
    };
    ok.as_bool().then_some(Mode {
        w: dm.dmPelsWidth,
        h: dm.dmPelsHeight,
        hz: dm.dmDisplayFrequency,
        bpp: dm.dmBitsPerPel,
    })
}

fn read_modes(device: &str) -> Vec<Mode> {
    let dev_w = wide(device);
    let mut out: Vec<Mode> = Vec::with_capacity(256);
    let mut i = 0u32;
    loop {
        let mut dm = blank_devmode();
        let ok = unsafe {
            EnumDisplaySettingsExW(
                PCWSTR(dev_w.as_ptr()),
                ENUM_DISPLAY_SETTINGS_MODE(i),
                &mut dm,
                Default::default(),
            )
        };
        if !ok.as_bool() {
            break;
        }
        i += 1;
        // Interlaced and sub-32-bit modes are noise for this tool.
        if dm.dmBitsPerPel >= 32 && dm.dmDisplayFrequency > 1 {
            out.push(Mode {
                w: dm.dmPelsWidth,
                h: dm.dmPelsHeight,
                hz: dm.dmDisplayFrequency,
                bpp: dm.dmBitsPerPel,
            });
        }
        if i > 4096 {
            break;
        }
    }
    out.sort_unstable_by(|a, b| b.pixels().cmp(&a.pixels()).then(b.hz.cmp(&a.hz)));
    out.dedup_by(|a, b| a.w == b.w && a.h == b.h && a.hz == b.hz);
    out
}

/// All desktop-attached monitors, primary first.
pub fn monitors() -> Vec<Monitor> {
    let mut out = Vec::new();
    for (idx, dev) in adapters().iter().enumerate() {
        // StateFlags is a bitflag newtype; compare the raw bits.
        let flags = dev.StateFlags.0;
        if flags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.0 == 0
            || flags & DISPLAY_DEVICE_MIRRORING_DRIVER.0 != 0
        {
            continue;
        }
        let device = from_wide(&dev.DeviceName);
        let modes = read_modes(&device);
        if modes.is_empty() {
            continue;
        }
        let current = read_current(&device).unwrap_or(modes[0]);
        let native = modes[0];
        let primary = flags & DISPLAY_DEVICE_PRIMARY_DEVICE.0 != 0;
        let mut name = friendly_name(&device, idx);
        if primary {
            name.push_str("  (primary)");
        }
        out.push(Monitor {
            device,
            name,
            primary,
            current,
            native,
            modes,
        });
    }
    out.sort_by_key(|m| !m.primary);
    out
}

fn disp_change_text(code: i32) -> String {
    let c = windows::Win32::Graphics::Gdi::DISP_CHANGE(code);
    match c {
        DISP_CHANGE_RESTART => "Windows wants a restart for this mode".into(),
        DISP_CHANGE_BADMODE => "the display does not accept this resolution/refresh pair".into(),
        DISP_CHANGE_BADFLAGS | DISP_CHANGE_BADPARAM => "bad parameters".into(),
        DISP_CHANGE_BADDUALVIEW => "not supported in this multi-monitor layout".into(),
        DISP_CHANGE_NOTUPDATED => "the registry could not be written".into(),
        DISP_CHANGE_FAILED => "the display driver refused the change".into(),
        _ => format!("driver error {code}"),
    }
}

/// Switch `device` to `mode`.
///
/// `persist` writes the mode into the registry so it survives a reboot; without
/// it the mode is session-only (`CDS_FULLSCREEN`) and Windows restores the
/// desktop mode on the next boot, which is the safety net for a game crash.
///
/// The mode is tested before it is applied, so a bad pair fails without the
/// screen going black.
pub fn apply_mode(device: &str, mode: Mode, persist: bool) -> SysResult<()> {
    let dev_w = wide(device);
    let mut dm = blank_devmode();
    dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
    dm.dmPelsWidth = mode.w;
    dm.dmPelsHeight = mode.h;
    dm.dmBitsPerPel = if mode.bpp == 0 { 32 } else { mode.bpp };
    if mode.hz > 0 {
        dm.dmDisplayFrequency = mode.hz;
    } else {
        dm.dmFields &= !DM_DISPLAYFREQUENCY;
    }

    let test = unsafe {
        ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), Some(&dm), None, CDS_TEST, None)
    };
    if test != DISP_CHANGE_SUCCESSFUL {
        return Err(SysError::Rejected(disp_change_text(test.0)));
    }

    let flags: CDS_TYPE = if persist {
        CDS_UPDATEREGISTRY
    } else {
        CDS_FULLSCREEN
    };
    let res =
        unsafe { ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), Some(&dm), None, flags, None) };
    if res == DISP_CHANGE_SUCCESSFUL {
        Ok(())
    } else {
        Err(SysError::Rejected(disp_change_text(res.0)))
    }
}

/// Put `device` back to whatever is stored in the registry for it.
pub fn restore_registry_mode(device: &str) -> SysResult<()> {
    let dev_w = wide(device);
    let res =
        unsafe { ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), None, None, CDS_TYPE(0), None) };
    if res == DISP_CHANGE_SUCCESSFUL {
        Ok(())
    } else {
        Err(SysError::Rejected(disp_change_text(res.0)))
    }
}

/// Best-effort GPU vendor, used only to show the right driver hint.
pub fn vendor() -> Vendor {
    for dev in adapters() {
        let s = from_wide(&dev.DeviceString).to_ascii_lowercase();
        if s.contains("nvidia") || s.contains("geforce") || s.contains("rtx") {
            return Vendor::Nvidia;
        }
        if s.contains("amd") || s.contains("radeon") {
            return Vendor::Amd;
        }
        if s.contains("intel") || s.contains("arc") {
            return Vendor::Intel;
        }
    }
    Vendor::Unknown
}
