//! Windows' own display scaling mode.
//!
//! This is the half of "true stretched" that resolution switching alone cannot
//! do. With `Scaling = 2` (stretched) Windows tells the scaler to fill the
//! panel, so a 4:3 mode covers all 2560x1440 pixels instead of sitting
//! pillarboxed in the middle of it.
//!
//! The values live under
//! `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Configuration\<topology>\<index>\Scaling`
//! where `<topology>` is one key per monitor arrangement Windows has ever seen.
//! The active one is not marked, so every topology is written and every previous
//! value is handed back to the caller for the undo path.

use std::mem::size_of;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_DWORD,
};

use super::{Scaling, ScalingBackup, SysError, SysResult};

const CONFIG_PATH: &str = r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Configuration";
const VALUE: &str = "Scaling";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// RAII wrapper: a leaked `HKEY` is a handle leak for the life of the process.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
}

fn open(root: HKEY, path: &str, write: bool) -> SysResult<Key> {
    let p = wide(path);
    let mut key = HKEY::default();
    let access = if write {
        KEY_READ | KEY_SET_VALUE | KEY_WOW64_64KEY
    } else {
        KEY_READ | KEY_WOW64_64KEY
    };
    let err = unsafe { RegOpenKeyExW(root, PCWSTR(p.as_ptr()), None, access, &mut key) };
    match err {
        ERROR_SUCCESS => Ok(Key(key)),
        ERROR_ACCESS_DENIED => Err(SysError::NeedsAdmin),
        e => Err(SysError::Other(format!(
            "registry key {path} unavailable (error {})",
            e.0
        ))),
    }
}

fn subkeys(key: &Key) -> Vec<String> {
    let mut out = Vec::new();
    let mut index = 0u32;
    loop {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let err = unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if err != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        index += 1;
        if index > 512 {
            break;
        }
    }
    out
}

fn read_dword(key: &Key, name: &str) -> Option<u32> {
    let n = wide(name);
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    let err = unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(n.as_ptr()),
            None,
            None,
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut size),
        )
    };
    (err == ERROR_SUCCESS).then_some(data)
}

fn write_dword(key: &Key, name: &str, value: u32) -> SysResult<()> {
    let n = wide(name);
    let bytes = value.to_ne_bytes();
    let err = unsafe {
        RegSetValueExW(
            key.0,
            PCWSTR(n.as_ptr()),
            None,
            REG_DWORD,
            Some(bytes.as_slice()),
        )
    };
    match err {
        ERROR_SUCCESS => Ok(()),
        ERROR_ACCESS_DENIED => Err(SysError::NeedsAdmin),
        e => Err(SysError::Other(format!("could not write {name}: {}", e.0))),
    }
}

/// Every `<topology>\<index>` path that holds (or should hold) a `Scaling` value.
fn scaling_paths() -> SysResult<Vec<String>> {
    let root = open(HKEY_LOCAL_MACHINE, CONFIG_PATH, false)?;
    let mut paths = Vec::new();
    for topology in subkeys(&root) {
        let topo_path = format!("{CONFIG_PATH}\\{topology}");
        let Ok(topo) = open(HKEY_LOCAL_MACHINE, &topo_path, false) else {
            continue;
        };
        for child in subkeys(&topo) {
            paths.push(format!("{topo_path}\\{child}"));
        }
    }
    if paths.is_empty() {
        return Err(SysError::Other(
            "Windows has no display configuration entries yet".into(),
        ));
    }
    Ok(paths)
}

/// The scaling mode currently in force, taken as the value most topologies agree
/// on. `None` when Windows has never written one.
pub fn read_scaling() -> Option<Scaling> {
    let paths = scaling_paths().ok()?;
    let mut counts = [0usize; 5];
    for p in &paths {
        if let Ok(key) = open(HKEY_LOCAL_MACHINE, p, false) {
            if let Some(v) = read_dword(&key, VALUE) {
                if (1..=4).contains(&v) {
                    counts[v as usize] += 1;
                }
            }
        }
    }
    let (best, n) = counts
        .iter()
        .enumerate()
        .skip(1)
        .max_by_key(|(_, c)| **c)
        .map(|(i, c)| (i as u32, *c))?;
    (n > 0).then(|| Scaling::from_u32(best)).flatten()
}

/// Set the scaling mode for every known topology.
///
/// Returns what was there before, so the change can be undone exactly. Needs an
/// elevated process; `SysError::NeedsAdmin` comes back otherwise and nothing has
/// been written.
pub fn set_scaling(mode: Scaling) -> SysResult<Vec<ScalingBackup>> {
    let paths = scaling_paths()?;

    // Fail before writing anything if we are not allowed to write at all.
    let probe = paths
        .iter()
        .find_map(|p| open(HKEY_LOCAL_MACHINE, p, true).err());
    if let Some(SysError::NeedsAdmin) = probe {
        return Err(SysError::NeedsAdmin);
    }

    let mut backups = Vec::with_capacity(paths.len());
    let mut written = 0usize;
    let mut last_err = None;
    for p in paths {
        let Ok(key) = open(HKEY_LOCAL_MACHINE, &p, true) else {
            continue;
        };
        let previous = read_dword(&key, VALUE);
        match write_dword(&key, VALUE, mode as u32) {
            Ok(()) => {
                written += 1;
                backups.push(ScalingBackup { path: p, previous });
            }
            Err(e) => last_err = Some(e),
        }
    }
    if written == 0 {
        return Err(last_err.unwrap_or(SysError::Other("no scaling entry was writable".into())));
    }
    Ok(backups)
}

/// Put the values from `set_scaling` back. Entries that had no value before are
/// set to `Default`, which is what Windows itself writes for "driver decides".
pub fn restore_scaling(backups: &[ScalingBackup]) -> SysResult<()> {
    let mut last_err = None;
    for b in backups {
        let Ok(key) = open(HKEY_LOCAL_MACHINE, &b.path, true) else {
            last_err = Some(SysError::NeedsAdmin);
            continue;
        };
        let value = b.previous.unwrap_or(Scaling::Default as u32);
        if let Err(e) = write_dword(&key, VALUE, value) {
            last_err = Some(e);
        }
    }
    match last_err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
