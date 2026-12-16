# Storage Optimization & Graphics mod for VODKA 0.7.6

**VODKA** is by **skuza** (https://github.com/skuza-oss/vodka). It is based on `larp` (LarpCity, https://github.com/larpcity/larp) and licensed GPL-3.0-or-later.

This modified version is by **أحمد معلش (AhmedM3lsh)**, 2026-12-16. The original name and author are unchanged everywhere. The launcher's **Credits** link, under Ko-fi in the sidebar, shows who modified this build and what changed (GPL-3.0 §5(a)).

## What it adds

### 1. Fast copies in the core (`LARP_FAST_DIRS`)
- `crates/larp-hle/src/modules/fast_dirs.rs` is a new module, hooked into `files.rs`.
- **What it redirects:** a **read-only** open by the title of a package file (`G:\…`) is redirected to the first folder in `LARP_FAST_DIRS` (`;`-separated, fastest first) that holds a copy. The copy must have **exactly the same size** and a **modification time no older than the original's**.
- **Which opens:**
  - `CreateFileW/A/2`, only with `OPEN_EXISTING` and no write, delete or ACL access rights;
  - `fopen`, `_wfopen`, `_wfsopen` and `_open`/`_wopen`, read-only modes only;
  - `std::_Fiopen` without `out`/`app`/`trunc`.
  - DirectStorage opens its files through `CreateFileW`, so it is covered too.
- **What it never does:** write into a fast folder. A missing, partial or stale copy only means the original is read.
- **Logging:** `launcher.log` gets the following lines:
  - `fast dirs: on` with the folders;
  - `fast dirs: reading the copy` once per file, with a running count;
  - a warning for each copy refused, with the reason.
- **Store keys:** the DirectStorage decoded-result store keys files by their original size and date (`files::fast_original`), so its entries stay valid whichever copy is read.

### 2. DirectStorage cache folder (`LARP_DSTORAGE_CACHE_DIR`)
- The decoded-result store (`dstorage/store.rs`) can live in its own folder, for example on an SSD, while the shader and pipeline caches stay where they are.
- **Shader cache safety:** both new variables are listed among the runtime-only switches in `crates/larp-gpu/src/pipeline/manifest.rs`. Setting them does not change the pipeline cache identity, so no shaders are rebuilt.

### 3. Storage manager (launcher, System → Storage)
- **Backend:** `launcher/src-tauri/src/storage.rs`. **UI:** `launcher/src/pages/storage.ts`.
- **Drives:** lists drives as NVMe, SATA SSD or HDD (`Get-PhysicalDisk`/`Get-Partition`, no rights needed), with free space and a headroom that is always kept free: **30 GB on the system drive, 10 GB elsewhere**.
- **Ranking:** ranks the game folder's heavy items by random-read impact.
  - High: `levels.rpf`, `data\ttdb\*`, `pack`, `navmeshes.rpf`, `anim.rpf`, `packs.rpf`, ….
  - Low: `audio.rpf` and `movies.rpf`, which are read sequentially.
- **Plan:** proposes a plan that fits the fastest drives above their headroom, with live free-space previews.
- **Modes:**
  - **Fast copies** (default, no admin): copy, preserve the modification time, verify (size, date, 33 spread 1 MiB samples or every byte), then list the folder in `fastStorageDirs`. Originals stay; this frees no hard disk space.
  - **Links** (optional): copy and verify, rename the original to `.vodka-bak`, then place a junction (folders) or a symbolic link (files; one UAC prompt without Developer Mode). If the link does not read back the copy, the original is restored.
- **Restore all** undoes everything from `storage-manifest.json`, which sits beside the launcher settings. **Delete backups** removes the `.vodka-bak` originals only when asked.
- **Moving the core:** "Move VODKA core" copies the `vodka.exe` folder (without data, cache and logs) to an SSD and points the settings at it.
- **DirectStorage cache card:** where the cache is, which drive kind, how much it stores, a recommended cap of `min(256, stored + free − headroom − 5)` GB, and a button to choose an SSD folder for it.
  - Once the storage manager is in use and no cap is set, the launcher applies that cap automatically.
- **Warnings:** the game folder, the core or the cache on an HDD, a dangerous cap, or a very low Stream Budget.

### 4. Graphics presets and ray tracing (Play page)
- **Five tiers** (Very Low, Low, Medium, High, Ultra) built only from settings the core really applies: `upscaler_mode`, `texture_detail`, `draw_scale`, `crowd_density`, `traffic_density` and `motion_blur`, plus the existing upscaler/FG/Reflex set.
- **What the tiers leave alone:** the console profile, the resolution, and depth of field/vignette/heat haze/dark edges. Those are part of the shader translation identity.
- **Ray tracing control:** Game default / Off (safe minimum) / Low / Medium / High / Ultra, using the title's `rt_directional_shadows`, `rt_local_shadows`, `rt_dynamic_shadows`, `rt_lod_light_shadows`, `bvh_quality` and `global_illumination_quality`.
  - VODKA always runs hardware RT. The title's RTGI needs it, and its old "RT off" broke indoor lighting (CHANGELOG 0.4.5 and 0.5.2), so **Off** is the lowest safe level, not a real off.
  - `reflection_quality` is left alone, because a crash was reported after changing it during play.

## Build
- `.github/workflows/build-mod.yml` runs `scripts/check.ps1` (core, CLI, launcher UI and Tauri tests) and `scripts/build-release.ps1 -SkipInstaller` on a free `windows-2025` runner. It uploads the portable build as the `vodka-storage-mod-win64` artifact.
- The first start of a newly built `vodka.exe` rebuilds the warm pipeline manifest **from the existing pipeline blobs** (`manifest.rs`: "rebuild the manifest entirely from existing blobs"), as every VODKA update does. The driver's pipelines are not recompiled.

## Text
- The mod's own UI text goes through `launcher/src/mod-i18n.ts` (`m()`/`mx()`): the launcher catalog first, then Arabic, then English. This keeps the launcher rule that every `t()` string exists in all 13 catalogs.
- Two keys were added to every catalog: `Very Low` and `Motion blur {0}`.
