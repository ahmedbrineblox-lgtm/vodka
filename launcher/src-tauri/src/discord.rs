//! Discord Rich Presence while the game runs (storage optimization mod by
//! أحمد معلش (AhmedM3lsh)). Off by default (`tuning.discordPresence`).
//!
//! Discord's local IPC: a named pipe `\\.\pipe\discord-ipc-N` (N 0..9),
//! frames of `op: u32 LE`, `len: u32 LE`, then `len` bytes of JSON. A
//! handshake (op 0) names the application, then `SET_ACTIVITY` (op 1) shows
//! "Playing" with the elapsed time. Closing the pipe clears the presence.
//!
//! Everything runs on one background thread. With Discord closed, no pipe
//! opens and the thread ends at once; any error simply ends it. The game is
//! never waited on or slowed by it.

use std::io::{Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::config::Tuning;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const POLL: Duration = Duration::from_secs(5);

fn frame(op: u32, json: &serde_json::Value) -> Vec<u8> {
    let body = json.to_string().into_bytes();
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Reads one frame and returns its op (the body is skipped). `None` on error.
fn read_frame(pipe: &mut impl Read) -> Option<u32> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head).ok()?;
    let op = u32::from_le_bytes(head[..4].try_into().ok()?);
    let len = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
    if len > 1 << 20 {
        return None;
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body).ok()?;
    Some(op)
}

/// A valid Discord application id: digits only.
pub(crate) fn client_id_valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(windows)]
fn open_pipe() -> Option<std::fs::File> {
    (0..10).find_map(|n| {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\discord-ipc-{n}"))
            .ok()
    })
}

#[cfg(not(windows))]
fn open_pipe() -> Option<std::fs::File> {
    None
}

/// Starts the presence for a game run if it is on, keeping it while
/// `running()` holds.
pub(crate) fn start(tuning: &Tuning, running: impl Fn() -> bool + Send + 'static) {
    if !tuning.discord_presence || !client_id_valid(tuning.discord_client_id.trim()) {
        return;
    }
    let client_id = tuning.discord_client_id.trim().to_owned();
    let spawned = std::thread::Builder::new().name("vodka-discord".into()).spawn(move || {
        let Some(mut pipe) = open_pipe() else {
            tracing::info!("discord presence: Discord is not running");
            return;
        };
        let started = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let handshake = serde_json::json!({ "v": 1, "client_id": client_id });
        if pipe.write_all(&frame(HANDSHAKE, &handshake)).is_err() || read_frame(&mut pipe).is_none() {
            tracing::info!("discord presence: handshake failed");
            return;
        }
        let activity = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "nonce": format!("vodka-{started}"),
            "args": {
                "pid": std::process::id(),
                "activity": {
                    "details": "Playing GTA VI",
                    "state": "VODKA",
                    "timestamps": { "start": started },
                },
            },
        });
        if pipe.write_all(&frame(FRAME, &activity)).is_err() || read_frame(&mut pipe).is_none() {
            tracing::info!("discord presence: could not set the activity");
            return;
        }
        tracing::info!("discord presence: shown");
        while running() {
            std::thread::sleep(POLL);
        }
        // Dropping the pipe ends the presence.
    });
    if let Err(error) = spawned {
        tracing::warn!(%error, "discord presence: no thread");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_carry_op_length_and_json() {
        let bytes = frame(1, &serde_json::json!({ "a": 1 }));
        assert_eq!(&bytes[..4], &1u32.to_le_bytes());
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8);
        assert_eq!(read_frame(&mut &bytes[..]), Some(1));
    }

    #[test]
    fn client_ids_are_digits() {
        assert!(client_id_valid("123456789012345678"));
        assert!(!client_id_valid(""));
        assert!(!client_id_valid("12ab"));
    }
}
