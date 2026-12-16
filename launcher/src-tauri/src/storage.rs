//! Multi-drive storage manager (Storage Optimization mod by
//! أحمد معلش (AhmedM3lsh), on VODKA by skuza).
//!
//! Players often keep the game on a hard disk and have some free space on
//! an NVMe or SATA SSD. This module:
//!
//! - lists the local drives with their kind (NVMe, SSD, HDD), free space
//!   and the headroom always left free (30 GB on the system drive, 10 GB on
//!   any other drive);
//! - scans the game folder and ranks its heavy files and folders by how
//!   much random reading they cause while playing;
//! - proposes a plan that fits the fastest drives' free space;
//! - applies it in one of two modes:
//!   - **Fast copies** (default, no administrator rights): the file or
//!     folder is copied to `<drive>:\VODKA-Fast\<same path>`, its
//!     modification time copied too, and the copy verified. The core reads
//!     such copies instead of the originals (`LARP_FAST_DIRS`); the
//!     originals stay untouched, so this frees no space on the hard disk.
//!   - **Links** (optional fallback that also frees hard disk space): the
//!     copy is verified, the original renamed to `<name>.vodka-bak`, and a
//!     directory junction (folders, no rights needed) or a symbolic link
//!     (files; one UAC prompt unless Developer Mode is on) put in its place.
//! - restores everything from its manifest (`storage-manifest.json` beside
//!   the launcher's settings), and moves the VODKA core to a faster drive.
//!
//! Nothing here deletes an original before a verified copy exists, and the
//! `.vodka-bak` backups are only removed when the player asks for it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::config::{Config, Paths};

pub(crate) const MANIFEST: &str = "storage-manifest.json";
pub(crate) const BACKUP_SUFFIX: &str = ".vodka-bak";
pub(crate) const FAST_FOLDER: &str = "VODKA-Fast";
/// Free space always left on the system drive and on any other drive.
pub(crate) const SYSTEM_HEADROOM_GB: f64 = 30.0;
pub(crate) const OTHER_HEADROOM_GB: f64 = 10.0;
/// Extra margin under the headroom for the DirectStorage cache cap.
pub(crate) const CACHE_MARGIN_GB: f64 = 5.0;
pub(crate) const MAX_CACHE_GB: u64 = 256;
/// Files below this size are not worth listing.
const MIN_FILE_BYTES: u64 = 64 << 20;
/// Root folders below this size are not worth listing.
const MIN_DIR_BYTES: u64 = 512 << 20;
const GIB: f64 = (1u64 << 30) as f64;
const COPY_BUFFER: usize = 8 << 20;

// ---------------------------------------------------------------------------
// Launch environment helpers (used by process::environment on every host).

/// `LARP_FAST_DIRS`: the existing fast folders, `;`-separated, in order.
pub(crate) fn fast_dirs_env(dirs: &[PathBuf]) -> String {
    dirs.iter()
        .filter(|dir| dir.is_dir())
        .map(|dir| dir.to_string_lossy().into_owned())
        .filter(|dir| !dir.contains(';'))
        .collect::<Vec<_>>()
        .join(";")
}

/// The DirectStorage decoded-result store's folder.
pub(crate) fn store_dir(paths: &Paths) -> PathBuf {
    if paths.dstorage_cache_dir.as_os_str().is_empty() {
        paths.cache_dir.join("dstorage")
    } else {
        paths.dstorage_cache_dir.clone()
    }
}

/// Bytes of the files directly in `dir` (the store keeps two files there).
fn top_bytes(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.metadata().ok())
                .filter(fs::Metadata::is_file)
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0)
}

/// The drive letter (upper case) of an absolute Windows path.
fn drive_letter(path: &Path) -> Option<char> {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    let mut chars = text.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    (letter.is_ascii_alphabetic() && chars.next() == Some(':')).then_some(letter)
}

fn system_letter() -> char {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|d| d.chars().next())
        .map_or('C', |c| c.to_ascii_uppercase())
}

fn headroom_for(letter: Option<char>) -> f64 {
    if letter == Some(system_letter()) { SYSTEM_HEADROOM_GB } else { OTHER_HEADROOM_GB }
}

#[cfg(windows)]
fn free_gb(path: &Path) -> Option<f64> {
    crate::platform::checks::free_gb(path)
}

#[cfg(not(windows))]
fn free_gb(_: &Path) -> Option<f64> {
    None
}

/// A safe DirectStorage cache cap for the store in `dir`: what it holds now
/// plus the drive's free space above its headroom and a margin, at most
/// 256 GB. `None` when the free space is unknown.
pub(crate) fn auto_cache_cap_gb(dir: &Path) -> Option<u64> {
    let free = free_gb(dir)?;
    let stored = top_bytes(dir) as f64 / GIB;
    let headroom = headroom_for(drive_letter(&absolute(dir)));
    let cap = stored + (free - headroom - CACHE_MARGIN_GB).max(0.0);
    Some((cap.max(0.0).floor() as u64).min(MAX_CACHE_GB))
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

// ---------------------------------------------------------------------------
// Drives.

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Drive {
    pub letter: String,
    pub disk: Option<u32>,
    /// `nvme`, `ssd`, `hdd` or `unknown`.
    pub kind: String,
    pub model: String,
    pub bus: String,
    pub free_gb: f64,
    pub size_gb: f64,
    pub system: bool,
    pub headroom_gb: f64,
    /// Free space above the headroom.
    pub usable_gb: f64,
}

impl Drive {
    fn fast(&self) -> bool {
        self.kind == "nvme" || self.kind == "ssd"
    }

    fn rank(&self) -> u8 {
        match self.kind.as_str() {
            "nvme" => 0,
            "ssd" => 1,
            "unknown" => 2,
            _ => 3,
        }
    }
}

/// The local fixed drives with a letter, fastest first.
#[cfg(not(windows))]
pub(crate) fn drives() -> Result<Vec<Drive>> {
    bail!("The storage manager is available on Windows only")
}

/// The local fixed drives with a letter, fastest first.
#[cfg(windows)]
pub(crate) fn drives() -> Result<Vec<Drive>> {
    {
        const SCRIPT: &str = "$ErrorActionPreference='SilentlyContinue';\
            $o=foreach($p in (Get-Partition | Where-Object DriveLetter)){\
            $d=Get-PhysicalDisk | Where-Object DeviceId -eq ([string]$p.DiskNumber) | Select-Object -First 1;\
            $v=Get-Volume -DriveLetter $p.DriveLetter;\
            if($v.DriveType -ne 'Fixed'){continue};\
            [pscustomobject]@{letter=[string]$p.DriveLetter;disk=$p.DiskNumber;media=[string]$d.MediaType;\
            bus=[string]$d.BusType;model=[string]$d.FriendlyName;free=[double]$v.SizeRemaining;size=[double]$v.Size}};\
            ConvertTo-Json -Compress -InputObject @($o)";
        let out = crate::platform::checks::run(
            "powershell.exe",
            &["-NoProfile", "-NonInteractive", "-Command", SCRIPT],
        )
        .context("Reading the drives (PowerShell)")?;
        parse_drives(&out)
    }
}

pub(crate) fn parse_drives(json: &str) -> Result<Vec<Drive>> {
    let value: serde_json::Value = serde_json::from_str(json.trim()).context("Parsing the drive list")?;
    let list = match value {
        serde_json::Value::Array(list) => list,
        single @ serde_json::Value::Object(_) => vec![single],
        _ => Vec::new(),
    };
    let system = system_letter();
    let mut drives: Vec<Drive> = list
        .iter()
        .filter_map(|d| {
            let letter = d.get("letter")?.as_str()?.trim().to_ascii_uppercase();
            let first = letter.chars().next()?;
            let media = d.get("media").and_then(|v| v.as_str()).unwrap_or_default();
            let bus = d.get("bus").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
            let kind = if bus.eq_ignore_ascii_case("NVMe") {
                "nvme"
            } else if media.eq_ignore_ascii_case("SSD") {
                "ssd"
            } else if media.eq_ignore_ascii_case("HDD") {
                "hdd"
            } else {
                "unknown"
            };
            let free_gb = d.get("free").and_then(serde_json::Value::as_f64).unwrap_or(0.0) / GIB;
            let size_gb = d.get("size").and_then(serde_json::Value::as_f64).unwrap_or(0.0) / GIB;
            let is_system = first == system;
            let headroom_gb = if is_system { SYSTEM_HEADROOM_GB } else { OTHER_HEADROOM_GB };
            Some(Drive {
                letter: first.to_string(),
                disk: d.get("disk").and_then(serde_json::Value::as_u64).map(|n| n as u32),
                kind: kind.to_owned(),
                model: d.get("model").and_then(|v| v.as_str()).unwrap_or_default().trim().to_owned(),
                bus,
                free_gb,
                size_gb,
                system: is_system,
                headroom_gb,
                usable_gb: (free_gb - headroom_gb).max(0.0),
            })
        })
        .collect();
    drives.sort_by(|a, b| a.rank().cmp(&b.rank()).then(b.usable_gb.total_cmp(&a.usable_gb)));
    Ok(drives)
}

fn drive_of<'a>(drives: &'a [Drive], path: &Path) -> Option<&'a Drive> {
    let letter = drive_letter(&real_path(path))?.to_string();
    drives.iter().find(|d| d.letter == letter)
}

/// Where `path` really lives (links and junctions followed).
fn real_path(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| absolute(path))
}

// ---------------------------------------------------------------------------
// Game folder scan and ranking.

/// How an item is read while playing: its priority (3 high, 2 medium,
/// 1 low), access pattern and order within its priority.
pub(crate) fn classify(rel: &str) -> (u8, &'static str, u32) {
    let rel = rel.replace('/', "\\").to_ascii_lowercase();
    const HIGH: &[&str] = &[
        "levels.rpf",
        "data\\ttdb\\maps",
        "data\\ttdb\\props",
        "data\\ttdb\\peds",
        "data\\ttdb\\interiors",
        "data\\ttdb\\terrain",
        "data\\ttdb\\vehicles",
        "data\\ttdb\\weapons",
        "pack",
        "navmeshes.rpf",
        "anim.rpf",
        "packs.rpf",
        "textures.rpf",
        "shaders.rpf",
        "data.rpf",
    ];
    if let Some(i) = HIGH.iter().position(|h| *h == rel) {
        return (3, "random", i as u32 + 1);
    }
    if rel.starts_with("data\\ttdb\\") {
        return (3, "random", 20);
    }
    match rel.as_str() {
        "audio.rpf" => (1, "sequential", 90),
        "movies.rpf" => (1, "sequential", 99),
        _ => (2, "mixed", 50),
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Item {
    /// Path below the game folder (`levels.rpf`, `data\ttdb\maps`).
    pub rel: String,
    pub dir: bool,
    pub bytes: u64,
    /// Drive letter where the item's bytes really are.
    pub drive: String,
    pub drive_kind: String,
    /// The link's target when the item is a link or junction.
    pub link: Option<String>,
    pub priority: u8,
    pub access: &'static str,
    pub rank: u32,
    /// The fast folder holding a valid copy, if any.
    pub fast_copy: Option<String>,
    /// `fast` or `links` when the storage manager placed it.
    pub managed: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pick {
    pub rel: String,
    pub target_dir: PathBuf,
    #[serde(default)]
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CacheAdvice {
    pub dir: String,
    pub drive: String,
    pub drive_kind: String,
    pub free_gb: f64,
    pub headroom_gb: f64,
    pub stored_gb: f64,
    pub recommended_gb: u64,
    pub current_gb: Option<u64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CoreInfo {
    pub path: String,
    pub drive: String,
    pub drive_kind: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Scan {
    pub game_dir: String,
    pub drives: Vec<Drive>,
    pub items: Vec<Item>,
    pub plan: Vec<Pick>,
    pub plan_bytes: u64,
    pub core: Option<CoreInfo>,
    pub cache: CacheAdvice,
    pub warnings: Vec<String>,
    pub manifest_entries: usize,
    pub backups_bytes: u64,
}

fn is_link(path: &Path) -> Option<PathBuf> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !reparse_point(&meta) {
        return None;
    }
    Some(fs::read_link(path).unwrap_or_else(|_| real_path(path)))
}

/// Whether the entry is a link or junction (a reparse point on Windows).
#[cfg(windows)]
fn reparse_point(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE: u32 = 0x400;
    meta.file_attributes() & REPARSE != 0
}

#[cfg(not(windows))]
fn reparse_point(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Total bytes and file count of a folder (links followed).
fn tally(dir: &Path) -> (u64, u64) {
    let (mut bytes, mut files) = (0u64, 0u64);
    let mut stack = vec![dir.to_owned()];
    let mut seen = 0usize;
    while let Some(next) = stack.pop() {
        seen += 1;
        if seen > 1_000_000 {
            break;
        }
        let Ok(entries) = fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::metadata(&path) else { continue };
            if meta.is_dir() {
                stack.push(path);
            } else {
                bytes += meta.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

fn skip_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(BACKUP_SUFFIX) || lower.ends_with(".bak") || lower.ends_with(".partial")
}

/// The heavy items of the game folder, ranked.
pub(crate) fn scan_items(config: &Config, drives: &[Drive], manifest: &Manifest) -> Result<Vec<Item>> {
    let game = &config.paths.game_dir;
    ensure!(game.is_dir(), "Choose the game folder first (Settings → Folders).");
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(game).context("Reading the game folder")?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if skip_name(&name) || name.eq_ignore_ascii_case("data") {
            continue;
        }
        found.push((name, entry.path()));
    }
    let ttdb = game.join("data").join("ttdb");
    if let Ok(entries) = fs::read_dir(&ttdb) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if skip_name(&name) {
                continue;
            }
            found.push((format!("data\\ttdb\\{name}"), entry.path()));
        }
    }
    let mut items = Vec::new();
    for (rel, path) in found {
        let Ok(meta) = fs::metadata(&path) else { continue };
        let dir = meta.is_dir();
        let bytes = if dir { tally(&path).0 } else { meta.len() };
        if (dir && bytes < MIN_DIR_BYTES && !rel.starts_with("data\\")) || (!dir && bytes < MIN_FILE_BYTES) || bytes == 0 {
            continue;
        }
        let (priority, access, rank) = classify(&rel);
        let drive = drive_of(drives, &path);
        let fast_copy = valid_fast_copy(&config.paths.fast_storage_dirs, &rel, &path, dir)
            .map(|d| d.to_string_lossy().into_owned());
        items.push(Item {
            managed: manifest.entries.iter().find(|e| e.rel.eq_ignore_ascii_case(&rel)).map(|e| e.mode.clone()),
            rel,
            dir,
            bytes,
            drive: drive.map(|d| d.letter.clone()).or_else(|| drive_letter(&real_path(&path)).map(String::from)).unwrap_or_default(),
            drive_kind: drive.map_or_else(|| "unknown".into(), |d| d.kind.clone()),
            link: is_link(&path).map(|p| p.to_string_lossy().into_owned()),
            priority,
            access,
            rank,
            fast_copy,
        });
    }
    items.sort_by(|a, b| b.priority.cmp(&a.priority).then(a.rank.cmp(&b.rank)).then(b.bytes.cmp(&a.bytes)));
    Ok(items)
}

/// Whether `copy` matches `original` the way the core requires: exactly
/// the same size and a modification time no older than the original's.
fn copy_matches(original: &Path, copy: &Path) -> bool {
    let (Ok(a), Ok(b)) = (fs::metadata(original), fs::metadata(copy)) else {
        return false;
    };
    let (Ok(ta), Ok(tb)) = (a.modified(), b.modified()) else {
        return false;
    };
    a.is_file() && b.is_file() && a.len() == b.len() && tb >= ta
}

fn valid_fast_copy<'a>(dirs: &'a [PathBuf], rel: &str, original: &Path, dir: bool) -> Option<&'a Path> {
    dirs.iter().map(PathBuf::as_path).find(|fast| {
        let copy = fast.join(rel);
        if !dir {
            return copy_matches(original, &copy);
        }
        let mut ok = copy.is_dir();
        walk_files(original, &mut |path, sub| {
            if ok && !copy_matches(path, &copy.join(sub)) {
                ok = false;
            }
        });
        ok
    })
}

/// Calls `each(path, path below root)` for every file under `root`.
fn walk_files(root: &Path, each: &mut dyn FnMut(&Path, &Path)) {
    let mut stack = vec![PathBuf::new()];
    while let Some(sub) = stack.pop() {
        let Ok(entries) = fs::read_dir(root.join(&sub)) else { continue };
        for entry in entries.flatten() {
            let rel = sub.join(entry.file_name());
            let path = root.join(&rel);
            match fs::metadata(&path) {
                Ok(meta) if meta.is_dir() => stack.push(rel),
                Ok(_) => each(&path, &rel),
                Err(_) => {}
            }
        }
    }
}

/// The plan: the highest-priority items not yet on a fast drive, placed
/// on the fastest drives that keep their headroom.
pub(crate) fn plan(items: &[Item], drives: &[Drive]) -> Vec<Pick> {
    let mut room: Vec<(String, f64)> = drives
        .iter()
        .filter(|d| d.fast())
        .map(|d| (d.letter.clone(), d.usable_gb - 1.0))
        .collect();
    let mut picks = Vec::new();
    for item in items {
        if item.priority < 2 || item.fast_copy.is_some() || item.managed.is_some() {
            continue;
        }
        if drives.iter().any(|d| d.letter == item.drive && d.fast()) {
            continue;
        }
        let gb = item.bytes as f64 / GIB;
        if let Some((letter, left)) = room.iter_mut().find(|(_, left)| *left >= gb) {
            *left -= gb;
            picks.push(Pick {
                rel: item.rel.clone(),
                target_dir: PathBuf::from(format!("{letter}:\\{FAST_FOLDER}")),
                bytes: item.bytes,
            });
        }
    }
    picks
}

pub(crate) fn cache_advice(config: &Config, drives: &[Drive]) -> CacheAdvice {
    let dir = store_dir(&config.paths);
    let drive = drive_of(drives, &dir);
    let letter = drive.map(|d| d.letter.clone()).unwrap_or_default();
    let free_gb = free_gb(&dir).or(drive.map(|d| d.free_gb)).unwrap_or(0.0);
    let headroom_gb = headroom_for(letter.chars().next());
    let stored_gb = top_bytes(&dir) as f64 / GIB;
    let recommended_gb = ((stored_gb + (free_gb - headroom_gb - CACHE_MARGIN_GB).max(0.0)).floor() as u64).min(MAX_CACHE_GB);
    let current_gb = config.launch.dstorage_cache_gb;
    let kind = drive.map_or_else(|| "unknown".to_owned(), |d| d.kind.clone());
    let mut warnings = Vec::new();
    if kind == "hdd" {
        warnings.push(format!(
            "The DirectStorage cache is on a hard disk ({letter}:). Its reads then wait for the disk: choose a folder on an SSD in System → Storage → DirectStorage cache."
        ));
    }
    match current_gb {
        None if recommended_gb < MAX_CACHE_GB => warnings.push(format!(
            "With no cap the cache may grow to 256 GB, more than {letter}: can spare. Use the recommended {recommended_gb} GB."
        )),
        Some(cap) if (cap as f64) > stored_gb + (free_gb - headroom_gb).max(0.0) => warnings.push(format!(
            "A {cap} GB cap can leave {letter}: below {headroom_gb:.0} GB free. Use the recommended {recommended_gb} GB."
        )),
        _ => {}
    }
    CacheAdvice {
        dir: dir.to_string_lossy().into_owned(),
        drive: letter,
        drive_kind: kind,
        free_gb,
        headroom_gb,
        stored_gb,
        recommended_gb,
        current_gb,
        warnings,
    }
}

fn core_info(config: &Config, drives: &[Drive]) -> Option<CoreInfo> {
    let exe = &config.paths.larp_exe;
    let dir = exe.parent()?;
    if !exe.is_file() {
        return None;
    }
    let drive = drive_of(drives, dir);
    Some(CoreInfo {
        path: dir.to_string_lossy().into_owned(),
        drive: drive.map(|d| d.letter.clone()).unwrap_or_default(),
        drive_kind: drive.map_or_else(|| "unknown".to_owned(), |d| d.kind.clone()),
        bytes: core_bytes(dir),
    })
}

/// The core folder's own files (its data, cache and logs folders excluded).
fn core_bytes(dir: &Path) -> u64 {
    let mut bytes = 0;
    walk_files(dir, &mut |path, rel| {
        if !core_excluded(rel) {
            bytes += fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        }
    });
    bytes
}

fn core_excluded(rel: &Path) -> bool {
    rel.components().next().is_some_and(|first| {
        let name = first.as_os_str().to_string_lossy().to_ascii_lowercase();
        matches!(name.as_str(), "data" | "cache" | "logs")
    })
}

pub(crate) fn scan(base: &Path, config: &Config) -> Result<Scan> {
    let drives = drives()?;
    let manifest = Manifest::load(base);
    let items = scan_items(config, &drives, &manifest)?;
    let plan = plan(&items, &drives);
    let cache = cache_advice(config, &drives);
    let core = core_info(config, &drives);
    let mut warnings = Vec::new();
    if let Some(game) = drive_of(&drives, &config.paths.game_dir).filter(|d| d.kind == "hdd") {
        let fast_room: f64 = drives.iter().filter(|d| d.fast()).map(|d| d.usable_gb).sum();
        warnings.push(format!(
            "The game folder is on a hard disk ({}:). Streaming stalls come from its random reads; {fast_room:.0} GB on faster drives can take its busiest files.",
            game.letter
        ));
    }
    if let Some(core) = core.as_ref().filter(|c| c.drive_kind == "hdd") {
        warnings.push(format!(
            "The VODKA core is on a hard disk ({}:). Moving it to an SSD speeds up starting the game.",
            core.drive
        ));
    }
    if let Some(budget) = config.launch.stream_budget
        && budget < 512
    {
        warnings.push(format!(
            "Stream Budget {budget} MB is very low: textures reload more often, which costs extra disk reads. Leave it blank for automatic."
        ));
    }
    let backups_bytes = manifest
        .entries
        .iter()
        .filter_map(|e| e.backup.as_ref())
        .map(|b| if b.is_dir() { tally(b).0 } else { fs::metadata(b).map(|m| m.len()).unwrap_or(0) })
        .sum();
    Ok(Scan {
        game_dir: config.paths.game_dir.to_string_lossy().into_owned(),
        plan_bytes: plan.iter().map(|p| p.bytes).sum(),
        drives,
        items,
        plan,
        core,
        cache,
        warnings,
        manifest_entries: manifest.entries.len(),
        backups_bytes,
    })
}

// ---------------------------------------------------------------------------
// Manifest.

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    pub rel: String,
    /// `fast` or `links`.
    pub mode: String,
    /// The verified copy.
    pub copy: PathBuf,
    /// The original, renamed (links mode, until cleaned up).
    pub backup: Option<PathBuf>,
    /// The link put in the original's place (links mode).
    pub link: Option<PathBuf>,
    pub bytes: u64,
    pub created: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Manifest {
    pub entries: Vec<Entry>,
}

impl Manifest {
    pub(crate) fn load(base: &Path) -> Manifest {
        fs::read_to_string(base.join(MANIFEST))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, base: &Path) -> Result<()> {
        let path = base.join(MANIFEST);
        if self.entries.is_empty() {
            let _ = fs::remove_file(&path);
            return Ok(());
        }
        let tmp = base.join(format!("{MANIFEST}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?).context("Writing the storage manifest")?;
        fs::rename(&tmp, &path).context("Saving the storage manifest")?;
        Ok(())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ---------------------------------------------------------------------------
// Copy and verify.

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    Fast,
    Links,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Verify {
    /// Size, modification time and 33 spread 1 MiB blocks compared.
    #[default]
    Sample,
    /// Every byte compared.
    Full,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Progress {
    pub rel: String,
    pub file: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub stage: &'static str,
}

/// Reports progress to the window (`storage-progress`).
pub(crate) trait Report {
    fn report(&self, progress: Progress);
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Outcome {
    pub config: Config,
    pub done: Vec<String>,
    pub failed: Vec<(String, String)>,
}

/// Copies `src` to `dst` through `dst.partial`, gives the copy the source's
/// modification time and verifies it.
fn copy_file(src: &Path, dst: &Path, verify: Verify, on_bytes: &mut dyn FnMut(u64)) -> Result<()> {
    use std::io::{Read, Write};
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    }
    let meta = fs::metadata(src).with_context(|| format!("Reading {}", src.display()))?;
    let partial = PathBuf::from(format!("{}.partial", dst.display()));
    {
        let mut from = fs::File::open(src).with_context(|| format!("Opening {}", src.display()))?;
        let mut to = fs::File::create(&partial).with_context(|| format!("Creating {}", partial.display()))?;
        let mut buffer = vec![0u8; COPY_BUFFER];
        loop {
            let n = from.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            to.write_all(&buffer[..n]).with_context(|| format!("Writing {}", partial.display()))?;
            on_bytes(n as u64);
        }
        to.flush()?;
        to.sync_all()?;
        to.set_modified(meta.modified()?)?;
    }
    if dst.exists() {
        fs::remove_file(dst).with_context(|| format!("Replacing {}", dst.display()))?;
    }
    fs::rename(&partial, dst).with_context(|| format!("Finishing {}", dst.display()))?;
    verify_copy(src, dst, verify)
}

fn verify_copy(src: &Path, dst: &Path, verify: Verify) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    ensure!(copy_matches(src, dst), "{}: the copy's size or date does not match", dst.display());
    let len = fs::metadata(src)?.len();
    let mut a = fs::File::open(src)?;
    let mut b = fs::File::open(dst)?;
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    let mut compare_at = |offset: u64, size: usize| -> Result<bool> {
        a.seek(SeekFrom::Start(offset))?;
        b.seek(SeekFrom::Start(offset))?;
        a.read_exact(&mut x[..size])?;
        b.read_exact(&mut y[..size])?;
        Ok(x[..size] == y[..size])
    };
    match verify {
        Verify::Sample => {
            for k in 0..=32u64 {
                let size = (1u64 << 20).min(len) as usize;
                let offset = (len - size as u64) * k / 32;
                ensure!(compare_at(offset, size)?, "{}: bytes differ at {offset}", dst.display());
            }
        }
        Verify::Full => {
            let mut offset = 0;
            while offset < len {
                let size = (1u64 << 20).min(len - offset) as usize;
                ensure!(compare_at(offset, size)?, "{}: bytes differ at {offset}", dst.display());
                offset += size as u64;
            }
        }
    }
    Ok(())
}

/// Copies a file or folder `src` to `dst`, verified.
fn copy_item(src: &Path, dst: &Path, rel: &str, verify: Verify, total: u64, report: &dyn Report) -> Result<()> {
    let mut done = 0u64;
    let mut last = 0u64;
    let mut tick = |file: &Path, n: u64, done: &mut u64| {
        *done += n;
        if *done - last >= 64 << 20 || *done == total {
            last = *done;
            report.report(Progress {
                rel: rel.to_owned(),
                file: file.to_string_lossy().into_owned(),
                done_bytes: *done,
                total_bytes: total,
                stage: "copy",
            });
        }
    };
    if fs::metadata(src)?.is_dir() {
        let mut files = Vec::new();
        walk_files(src, &mut |path, sub| files.push((path.to_owned(), sub.to_owned())));
        for (path, sub) in files {
            copy_file(&path, &dst.join(&sub), verify, &mut |n| tick(&sub, n, &mut done))?;
        }
        let (a, b) = (tally(src), tally(dst));
        ensure!(a == b, "{}: the copied folder differs ({} vs {} files)", dst.display(), a.1, b.1);
    } else {
        copy_file(src, dst, verify, &mut |n| tick(Path::new(rel), n, &mut done))?;
    }
    report.report(Progress { rel: rel.to_owned(), file: String::new(), done_bytes: total, total_bytes: total, stage: "verified" });
    Ok(())
}

fn remove_any(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if is_link(path).is_some() {
        // Only the link goes; its target is untouched.
        if meta.is_dir() { fs::remove_dir(path)? } else { fs::remove_file(path)? }
    } else if meta.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{suffix}", path.display()))
}

#[cfg(windows)]
fn make_link(link: &Path, target: &Path, dir: bool) -> Result<()> {
    if dir {
        // A directory junction needs no administrator rights.
        let status = std::process::Command::new("cmd.exe")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .status()
            .context("Running mklink")?;
        ensure!(status.success() && link.is_dir(), "Could not create the junction {}", link.display());
        return Ok(());
    }
    if std::os::windows::fs::symlink_file(target, link).is_ok() {
        return Ok(());
    }
    // Without Developer Mode a file symbolic link needs one UAC prompt.
    let quote = crate::platform::ps_single_quote;
    crate::platform::checks::elevated_powershell(&format!(
        "New-Item -ItemType SymbolicLink -Path {} -Target {} | Out-Null",
        quote(&link.to_string_lossy()),
        quote(&target.to_string_lossy())
    ))?;
    ensure!(link.is_file(), "Could not create the link {}", link.display());
    Ok(())
}

#[cfg(not(windows))]
fn make_link(_: &Path, _: &Path, _: bool) -> Result<()> {
    bail!("Links are available on Windows only")
}

/// Orders the fast folders by drive speed (NVMe, then SATA SSD).
fn order_fast_dirs(dirs: &mut Vec<PathBuf>, drives: &[Drive]) {
    let rank = |dir: &PathBuf| drive_of(drives, dir).map_or(9, Drive::rank);
    dirs.sort_by_key(rank);
    dirs.dedup();
}

/// Applies `picks` in `mode`.
pub(crate) fn apply(base: &Path, mut config: Config, picks: Vec<Pick>, mode: Mode, verify: Verify, report: &dyn Report) -> Result<Outcome> {
    let drives = drives()?;
    let game = config.paths.game_dir.clone();
    ensure!(game.is_dir(), "Choose the game folder first (Settings → Folders).");
    let mut manifest = Manifest::load(base);
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for pick in picks {
        let rel = pick.rel.replace('/', "\\");
        let result = (|| -> Result<()> {
            ensure!(!rel.contains("..") && !rel.is_empty(), "Invalid item");
            ensure!(
                !manifest.entries.iter().any(|e| e.rel.eq_ignore_ascii_case(&rel)),
                "Already placed by the storage manager: restore it first"
            );
            let src = game.join(&rel);
            let meta = fs::metadata(&src).with_context(|| format!("{rel} is missing"))?;
            let dir = meta.is_dir();
            let bytes = if dir { tally(&src).0 } else { meta.len() };
            let target = absolute(&pick.target_dir);
            ensure!(!real_path(&target).starts_with(real_path(&game)), "The target folder is inside the game folder");
            fs::create_dir_all(&target).with_context(|| format!("Creating {}", target.display()))?;
            let headroom = headroom_for(drive_letter(&target));
            let free = free_gb(&target).unwrap_or(0.0);
            ensure!(
                free - bytes as f64 / GIB >= headroom,
                "{} would drop below {headroom:.0} GB free",
                target.display()
            );
            let copy = target.join(&rel);
            match mode {
                Mode::Fast => {
                    copy_item(&src, &copy, &rel, verify, bytes, report)?;
                    manifest.entries.push(Entry { rel: rel.clone(), mode: "fast".into(), copy, backup: None, link: None, bytes, created: now() });
                    if !config.paths.fast_storage_dirs.iter().any(|d| absolute(d) == target) {
                        config.paths.fast_storage_dirs.push(target.clone());
                    }
                    order_fast_dirs(&mut config.paths.fast_storage_dirs, &drives);
                }
                Mode::Links => {
                    ensure!(is_link(&src).is_none(), "{rel} is already a link: use Fast copies, or restore it first");
                    copy_item(&src, &copy, &rel, verify, bytes, report)?;
                    let backup = with_suffix(&src, BACKUP_SUFFIX);
                    ensure!(!backup.exists(), "{} already exists", backup.display());
                    fs::rename(&src, &backup).with_context(|| format!("Renaming {rel} (is the game running?)"))?;
                    if let Err(error) = make_link(&src, &copy, dir) {
                        let _ = fs::rename(&backup, &src);
                        return Err(error);
                    }
                    let linked = if dir { tally(&src) == tally(&copy) } else { copy_matches(&backup, &src) };
                    if !linked {
                        let _ = remove_any(&src);
                        let _ = fs::rename(&backup, &src);
                        bail!("The link for {rel} did not read back the copy; restored the original");
                    }
                    manifest.entries.push(Entry { rel: rel.clone(), mode: "links".into(), copy, backup: Some(backup), link: Some(src), bytes, created: now() });
                }
            }
            manifest.save(base)?;
            Ok(())
        })();
        match result {
            Ok(()) => done.push(rel),
            Err(error) => failed.push((rel, format!("{error:#}"))),
        }
    }
    Ok(Outcome { config, done, failed })
}

/// Undoes every placement in the manifest: fast copies are deleted, links
/// replaced by their originals again.
pub(crate) fn restore_all(base: &Path, mut config: Config, report: &dyn Report) -> Result<Outcome> {
    let mut manifest = Manifest::load(base);
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    let game = config.paths.game_dir.clone();
    let mut kept = Vec::new();
    for entry in manifest.entries.drain(..).rev() {
        let result = (|| -> Result<()> {
            ensure!(!real_path(&entry.copy).starts_with(real_path(&game)), "Refusing to delete inside the game folder");
            match entry.mode.as_str() {
                "fast" => {
                    if entry.copy.exists() {
                        remove_any(&entry.copy)?;
                    }
                }
                _ => {
                    let link = entry.link.clone().unwrap_or_else(|| game.join(&entry.rel));
                    match entry.backup.as_ref().filter(|b| b.exists()) {
                        Some(backup) => {
                            if fs::symlink_metadata(&link).is_ok() {
                                ensure!(is_link(&link).is_some(), "{} is no longer a link; left as is", link.display());
                                remove_any(&link)?;
                            }
                            fs::rename(backup, &link)?;
                        }
                        None => {
                            // Backups were cleaned up: copy the fast copy back first.
                            ensure!(entry.copy.exists(), "Neither the backup nor the copy of {} exists", entry.rel);
                            let staged = with_suffix(&link, ".restoring");
                            copy_item(&entry.copy, &staged, &entry.rel, Verify::Sample, entry.bytes, report)?;
                            if fs::symlink_metadata(&link).is_ok() {
                                remove_any(&link)?;
                            }
                            fs::rename(&staged, &link)?;
                        }
                    }
                    if entry.copy.exists() {
                        remove_any(&entry.copy)?;
                    }
                }
            }
            Ok(())
        })();
        match result {
            Ok(()) => done.push(entry.rel.clone()),
            Err(error) => {
                failed.push((entry.rel.clone(), format!("{error:#}")));
                kept.push(entry);
            }
        }
    }
    kept.reverse();
    manifest.entries = kept;
    manifest.save(base)?;
    if manifest.entries.iter().all(|e| e.mode != "fast") {
        for dir in config.paths.fast_storage_dirs.drain(..) {
            // Leaves only empty folders behind; never deletes other files.
            remove_empty_dirs(&dir);
        }
    }
    Ok(Outcome { config, done, failed })
}

fn remove_empty_dirs(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                remove_empty_dirs(&entry.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

/// Deletes the `.vodka-bak` originals of links (after the player tested
/// the game); returns the bytes freed.
pub(crate) fn cleanup_backups(base: &Path) -> Result<u64> {
    let mut manifest = Manifest::load(base);
    let mut freed = 0;
    for entry in &mut manifest.entries {
        let Some(backup) = entry.backup.take() else { continue };
        if !backup.exists() {
            continue;
        }
        let name = backup.to_string_lossy().to_ascii_lowercase();
        ensure!(name.ends_with(BACKUP_SUFFIX), "Refusing to delete {}", backup.display());
        ensure!(entry.copy.exists(), "The copy of {} is missing: keeping its backup", entry.rel);
        freed += if backup.is_dir() { tally(&backup).0 } else { fs::metadata(&backup)?.len() };
        remove_any(&backup)?;
    }
    manifest.save(base)?;
    Ok(freed)
}

/// Copies the VODKA core's folder (without its data, cache and logs) to
/// `<target>\VODKA` and points the settings at the copy. The original stays.
pub(crate) fn move_core(mut config: Config, target: &Path, report: &dyn Report) -> Result<Config> {
    let exe = config.paths.larp_exe.clone();
    ensure!(exe.is_file(), "Choose the VODKA core first (Settings → Folders).");
    let from = exe.parent().context("The core has no folder")?.to_owned();
    let to = absolute(target).join("VODKA");
    ensure!(!to.exists() || fs::read_dir(&to)?.next().is_none(), "{} already exists and is not empty", to.display());
    let total = core_bytes(&from);
    let headroom = headroom_for(drive_letter(&to));
    ensure!(free_gb(target).unwrap_or(0.0) - total as f64 / GIB >= headroom, "{} would drop below {headroom:.0} GB free", target.display());
    let mut files = Vec::new();
    walk_files(&from, &mut |path, rel| {
        if !core_excluded(rel) {
            files.push((path.to_owned(), rel.to_owned()));
        }
    });
    let mut done = 0;
    for (path, rel) in files {
        copy_file(&path, &to.join(&rel), Verify::Sample, &mut |n| {
            done += n;
        })?;
        report.report(Progress { rel: "core".into(), file: rel.to_string_lossy().into_owned(), done_bytes: done, total_bytes: total, stage: "copy" });
    }
    config.paths.larp_exe = to.join(exe.file_name().context("The core has no name")?);
    ensure!(config.paths.larp_exe.is_file(), "The copied core is missing");
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_random_reads_first() {
        assert_eq!(classify("levels.rpf").0, 3);
        assert_eq!(classify("data/ttdb/maps").1, "random");
        assert_eq!(classify("DATA\\TTDB\\UI").0, 3);
        assert_eq!(classify("movies.rpf"), (1, "sequential", 99));
        assert_eq!(classify("audio.rpf").0, 1);
        assert!(classify("levels.rpf").2 < classify("pack").2);
    }

    #[test]
    fn parses_single_and_many_drives() {
        let one = r#"{"letter":"D","disk":0,"media":"HDD","bus":"SATA","model":"WD","free":107374182400,"size":500107862016}"#;
        let drives = parse_drives(one).unwrap();
        assert_eq!(drives.len(), 1);
        assert_eq!(drives[0].kind, "hdd");
        let many = r#"[{"letter":"E","disk":2,"media":"HDD","bus":"SATA","free":1,"size":2},
            {"letter":"F","disk":3,"media":"SSD","bus":"NVMe","free":214748364800,"size":500000000000}]"#;
        let drives = parse_drives(many).unwrap();
        assert_eq!(drives[0].letter, "F");
        assert_eq!(drives[0].kind, "nvme");
        assert!((drives[0].usable_gb - (200.0 - drives[0].headroom_gb)).abs() < 0.01);
    }

    #[test]
    fn plan_fits_fast_drives_and_skips_low_priority() {
        let drive = |letter: &str, kind: &str, usable: f64| Drive {
            letter: letter.into(), disk: None, kind: kind.into(), model: String::new(), bus: String::new(),
            free_gb: usable + 10.0, size_gb: 500.0, system: false, headroom_gb: 10.0, usable_gb: usable,
        };
        let item = |rel: &str, gb: u64| {
            let (priority, access, rank) = classify(rel);
            Item { rel: rel.into(), dir: false, bytes: gb << 30, drive: "D".into(), drive_kind: "hdd".into(), link: None,
                priority, access, rank, fast_copy: None, managed: None }
        };
        let drives = [drive("F", "nvme", 30.0), drive("C", "ssd", 80.0), drive("D", "hdd", 300.0)];
        let items = [item("levels.rpf", 71), item("data\\ttdb\\maps", 14), item("movies.rpf", 8)];
        let picks = plan(&items, &drives);
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0].rel, "levels.rpf");
        assert!(picks[0].target_dir.starts_with("C:\\"));
        assert!(picks[1].target_dir.starts_with("F:\\"));
        assert!(picks.iter().all(|p| p.rel != "movies.rpf"));
    }

    #[test]
    fn fast_dirs_env_keeps_existing_folders_in_order() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("a");
        let b = temp.path().join("b");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        let env = fast_dirs_env(&[b.clone(), temp.path().join("missing"), a.clone()]);
        assert_eq!(env, format!("{};{}", b.display(), a.display()));
    }

    struct Quiet;
    impl Report for Quiet {
        fn report(&self, _: Progress) {}
    }

    #[test]
    fn copies_verify_and_keep_the_date() {
        let temp = tempfile::tempdir().unwrap();
        let src = temp.path().join("src.bin");
        fs::write(&src, (0..3_000_000u32).map(|i| (i % 251) as u8).collect::<Vec<_>>()).unwrap();
        let dst = temp.path().join("out").join("src.bin");
        copy_item(&src, &dst, "src.bin", Verify::Full, 3_000_000, &Quiet).unwrap();
        assert!(copy_matches(&src, &dst));
        assert_eq!(fs::read(&src).unwrap(), fs::read(&dst).unwrap());
    }
}
