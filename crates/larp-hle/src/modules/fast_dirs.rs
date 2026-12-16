//! Fast copies of the title's package files (`LARP_FAST_DIRS`).
//!
//! Players who keep the game on a hard disk can copy its most read files
//! (the launcher's storage manager does it) to folders on faster drives:
//! `LARP_FAST_DIRS` lists those folders, separated by `;`, fastest first.
//! Each mirrors the package folder's layout (`<dir>\levels.rpf`,
//! `<dir>\data\ttdb\maps\..`). When the title opens a file of its package
//! (`G:\..`) for reading only, the first folder holding a copy of that file
//! with exactly the original's size and a modification time no older than
//! the original's is opened instead. The original stays where it is, so a
//! missing, partial or stale copy only means the original is read.
//!
//! Only opens that cannot write are redirected (the callers in `files`
//! decide), so nothing is ever written into a fast folder. Each file is
//! decided once per run; the first redirect of each file and every refused
//! copy are logged at info and warning level, so `launcher.log` shows which
//! files were read from which folder.
//!
//! The DirectStorage store keys a file by its title path, size and
//! modification time (`dstorage::store::FileId`): [`original_meta`] gives it
//! the original's, so the store's entries stay valid whichever copy is read.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::MetadataExt;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

const SEPARATORS: [u16; 2] = [b'\\' as u16, b'/' as u16];
const BACKSLASH: u16 = b'\\' as u16;
const VERBATIM: [u16; 4] = [b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16];
/// Host paths from this length on take the `\\?\` form (as `files` does).
const LONG: usize = 248;

/// The folders, absolute, without trailing separators, fastest first.
fn dirs() -> &'static [Vec<u16>] {
    static DIRS: OnceLock<Vec<Vec<u16>>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let Some(list) = std::env::var_os("LARP_FAST_DIRS") else {
            return Vec::new();
        };
        let list = list.to_string_lossy().into_owned();
        let mut dirs = Vec::new();
        for entry in list.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let path = std::path::Path::new(entry);
            if !path.is_dir() {
                tracing::warn!(dir = entry, "fast dirs: folder missing, not used");
                continue;
            }
            let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
            let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
            while wide.len() > 3 && wide.last().is_some_and(|c| SEPARATORS.contains(c)) {
                wide.pop();
            }
            if !dirs.contains(&wide) {
                dirs.push(wide);
            }
        }
        if !dirs.is_empty() {
            let shown: Vec<String> = dirs.iter().map(|d| String::from_utf16_lossy(d)).collect();
            tracing::info!(folders = %shown.join("; "), "fast dirs: on");
        }
        dirs
    })
}

/// Whether any fast folder is configured.
pub(crate) fn enabled() -> bool {
    !dirs().is_empty()
}

/// What was decided for one package file.
struct Choice {
    /// The copy to open, NUL-terminated; `None` reads the original.
    host: Option<Vec<u16>>,
    /// The original's size and modification time (FILETIME ticks).
    size: u64,
    time: u64,
}

static CHOICES: OnceLock<Mutex<HashMap<Vec<u16>, Choice>>> = OnceLock::new();
static SERVED_FILES: AtomicU64 = AtomicU64::new(0);
static SERVED_OPENS: AtomicU64 = AtomicU64::new(0);

fn choices() -> MutexGuard<'static, HashMap<Vec<u16>, Choice>> {
    CHOICES
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// `tail` (the path below the package root) with `/` as `\`, no empty or
/// `.` parts, `..` resolved (stopping at the root). `None` for the root.
fn normalize(tail: &[u16]) -> Option<Vec<u16>> {
    let dot = u16::from(b'.');
    let mut parts: Vec<&[u16]> = Vec::new();
    for part in tail.split(|c| SEPARATORS.contains(c)) {
        match part {
            [] => {}
            [d] if *d == dot => {}
            [d, e] if [*d, *e] == [dot; 2] => drop(parts.pop()),
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(tail.len());
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push(BACKSLASH);
        }
        out.extend_from_slice(part);
    }
    Some(out)
}

/// The decision map's key: the normalized tail in lower case.
fn key(tail: &[u16]) -> Vec<u16> {
    String::from_utf16_lossy(tail).to_lowercase().encode_utf16().collect()
}

fn os(path: &[u16]) -> OsString {
    let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    OsString::from_wide(&path[..end])
}

/// The host path of `tail` in `dir`, NUL-terminated (`\\?\` when long).
fn join(dir: &[u16], tail: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(dir.len() + tail.len() + 6);
    if dir.len() + tail.len() + 1 >= LONG && !dir.starts_with(&VERBATIM) {
        out.extend_from_slice(&VERBATIM);
    }
    out.extend_from_slice(dir);
    out.push(BACKSLASH);
    out.extend_from_slice(tail);
    out.push(0);
    out
}

/// The copy to open instead of `original` (the package file's host path,
/// NUL-terminated) for a read-only open of `tail` (below the package
/// root), if a fast folder holds a usable one.
pub(crate) fn redirect(tail: &[u16], original: &[u16]) -> Option<Vec<u16>> {
    let dirs = dirs();
    if dirs.is_empty() {
        return None;
    }
    let tail = normalize(tail)?;
    let key = key(&tail);
    if let Some(choice) = choices().get(&key) {
        if choice.host.is_some() {
            SERVED_OPENS.fetch_add(1, Relaxed);
        }
        return choice.host.clone();
    }
    // Decided without the lock: the disk is asked for metadata below, and a
    // hard disk must not hold every other open behind it. Two threads may
    // decide the same file at once; they reach the same answer.
    let shown = String::from_utf16_lossy(&tail);
    let Ok(meta) = std::fs::metadata(os(original)) else {
        // The title also probes for files that do not exist.
        return None;
    };
    if !meta.is_file() {
        choices().insert(key, Choice { host: None, size: 0, time: 0 });
        return None;
    }
    let (size, time) = (meta.file_size(), meta.last_write_time());
    let mut host = None;
    for dir in dirs {
        let candidate = join(dir, &tail);
        let Ok(copy) = std::fs::metadata(os(&candidate)) else {
            continue;
        };
        let folder = String::from_utf16_lossy(dir);
        if !copy.is_file() {
            tracing::warn!(file = %shown, %folder, "fast dirs: not a file, copy not used");
        } else if copy.file_size() != size {
            tracing::warn!(
                file = %shown, %folder, copy_bytes = copy.file_size(), original_bytes = size,
                "fast dirs: size differs from the original, copy not used"
            );
        } else if copy.last_write_time() < time {
            tracing::warn!(file = %shown, %folder, "fast dirs: copy older than the original, not used");
        } else {
            let files = SERVED_FILES.fetch_add(1, Relaxed) + 1;
            SERVED_OPENS.fetch_add(1, Relaxed);
            tracing::info!(
                file = %shown, %folder, mb = size >> 20, files_served = files,
                "fast dirs: reading the copy"
            );
            host = Some(candidate);
            break;
        }
    }
    choices().entry(key).or_insert(Choice { host: host.clone(), size, time });
    host
}

/// The original's size and modification time for a package file the title
/// opened as `title_tail` (below the package root) if a copy was opened
/// instead.
pub(crate) fn original_meta(title_tail: &[u16]) -> Option<(u64, u64)> {
    if !enabled() {
        return None;
    }
    let tail = normalize(title_tail)?;
    let choices = choices();
    let choice = choices.get(&key(&tail))?;
    choice.host.as_ref()?;
    Some((choice.size, choice.time))
}

/// Files and opens served from fast folders so far (for reports).
pub fn served() -> (u64, u64) {
    (SERVED_FILES.load(Relaxed), SERVED_OPENS.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn normalize_resolves_separators_and_dots() {
        assert_eq!(normalize(&w(r"\data/ttdb\.\maps\x.ttpf")), Some(w(r"data\ttdb\maps\x.ttpf")));
        assert_eq!(normalize(&w(r"\a\..\..\levels.rpf")), Some(w("levels.rpf")));
        assert_eq!(normalize(&w(r"\")), None);
    }

    #[test]
    fn join_takes_the_long_form_when_needed() {
        let short = join(&w(r"C:\fast"), &w("levels.rpf"));
        assert_eq!(short, [w(r"C:\fast\levels.rpf"), vec![0]].concat());
        let long_dir = format!(r"C:\{}", "d".repeat(260));
        let long = join(&w(&long_dir), &w("x"));
        assert!(long.starts_with(&VERBATIM));
    }

    #[test]
    fn key_ignores_case() {
        assert_eq!(key(&w(r"Data\TTDB\Maps")), key(&w(r"data\ttdb\maps")));
    }
}
