//! Finding, starting and watching VALORANT.
//!
//! Nothing here touches the game's memory or its files: the launcher is started
//! the same way a desktop shortcut starts it, and the only thing read back is
//! whether the process exists, so the desktop mode can be put back when the
//! player is done.

use std::mem::size_of;
use std::path::PathBuf;
use std::process::Command;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

use super::{SysError, SysResult};

const GAME_PROCESS: &str = "VALORANT-Win64-Shipping.exe";

/// Where Riot records its installs. Plain JSON, no registry needed.
const INSTALLS_JSON: &str = r"C:\ProgramData\Riot Games\RiotClientInstalls.json";

/// Locate `RiotClientServices.exe`.
pub fn find_riot_client() -> Option<PathBuf> {
    if let Ok(text) = std::fs::read_to_string(INSTALLS_JSON) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
            for key in ["rc_live", "rc_default", "rc_beta", "rc_esports"] {
                if let Some(p) = json.get(key).and_then(|v| v.as_str()) {
                    let path = PathBuf::from(p);
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }
    let guesses = [
        r"C:\Riot Games\Riot Client\RiotClientServices.exe",
        r"C:\Program Files\Riot Games\Riot Client\RiotClientServices.exe",
        r"C:\Program Files (x86)\Riot Games\Riot Client\RiotClientServices.exe",
        r"D:\Riot Games\Riot Client\RiotClientServices.exe",
    ];
    guesses.iter().map(PathBuf::from).find(|p| p.is_file())
}

/// Start the game through the Riot client, detached from this process.
pub fn launch_valorant(client: &PathBuf) -> SysResult<()> {
    if !client.is_file() {
        return Err(SysError::Other(format!(
            "Riot Client not found at {}",
            client.display()
        )));
    }
    Command::new(client)
        .args(["--launch-product=valorant", "--launch-patchline=live"])
        .spawn()
        .map(|_| ())
        .map_err(|e| SysError::Other(format!("could not start the Riot Client: {e}")))
}

/// Whether the game's own process is alive right now.
///
/// One ToolHelp snapshot, ~1 ms, cheap enough for a 2 s poll and far cheaper
/// than keeping a process-list crate in the binary.
pub fn is_game_running() -> bool {
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if name.eq_ignore_ascii_case(GAME_PROCESS) {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        found
    }
}
