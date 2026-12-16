// Storage manager section of the System page (Storage Optimization mod by
// أحمد معلش (AhmedM3lsh), on VODKA by skuza). The work happens in the
// launcher's `storage.rs`; this file shows drives, the game's heavy files
// and the plan, and runs the actions.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { confirmAction } from '../confirm'
import { setNotice } from '../feedback'
import { saveConfig } from '../persistence'
import { m, mx } from '../mod-i18n'
import { formatBytes } from '../render'
import { state } from '../state'
import type { Config, Paths, Tuning } from '../types'
import { esc } from '../ui'
import { views } from '../views'

import './storage.css'

/** The storage manager's own path fields (kept off `Paths` so path rows stay strings). */
export type StoragePaths = Paths & { fastStorageDirs?: string[]; dstorageCacheDir?: string }

type Drive = {
  letter: string; disk: number | null; kind: 'nvme' | 'ssd' | 'hdd' | 'unknown'; model: string; bus: string
  freeGb: number; sizeGb: number; system: boolean; headroomGb: number; usableGb: number
}
type Item = {
  rel: string; dir: boolean; bytes: number; drive: string; driveKind: string; link: string | null
  priority: number; access: 'random' | 'mixed' | 'sequential'; rank: number; fastCopy: string | null; managed: string | null
}
type Pick = { rel: string; targetDir: string; bytes: number }
type CacheAdvice = {
  dir: string; drive: string; driveKind: string; freeGb: number; headroomGb: number; storedGb: number
  recommendedGb: number; currentGb: number | null; warnings: string[]
}
type Scan = {
  gameDir: string; drives: Drive[]; items: Item[]; plan: Pick[]; planBytes: number
  core: { path: string; drive: string; driveKind: string; bytes: number } | null
  cache: CacheAdvice; warnings: string[]; manifestEntries: number; backupsBytes: number
}
type Outcome = { config: Config; done: string[]; failed: [string, string][] }
type Progress = { rel: string; file: string; doneBytes: number; totalBytes: number; stage: string }

const GB = 1024 ** 3
const view = {
  scan: null as Scan | null,
  loading: false,
  busy: '',
  error: '',
  mode: 'fast' as 'fast' | 'links',
  verify: 'sample' as 'sample' | 'full',
  selected: new Map<string, string>(), // rel -> target folder
  progress: null as Progress | null,
}
let listening = false

function paths(): StoragePaths {
  return state.config.paths as StoragePaths
}

const kindLabel = (kind: string) => ({ nvme: 'NVMe SSD', ssd: 'SATA SSD', hdd: mx('Hard disk'), unknown: mx('Unknown') } as Record<string, string>)[kind] ?? kind
const fastKind = (kind: string) => kind === 'nvme' || kind === 'ssd'

/** Free space each target drive keeps after the selected copies. */
function plannedFree(drive: Drive): number {
  let gb = drive.freeGb
  for (const [rel, target] of view.selected) {
    if (target.slice(0, 1).toUpperCase() !== drive.letter) continue
    const item = view.scan?.items.find(i => i.rel === rel)
    if (item) gb -= item.bytes / GB
  }
  return gb
}

function renderDrive(drive: Drive): string {
  const after = plannedFree(drive)
  const used = Math.max(0, Math.min(100, (1 - drive.freeGb / Math.max(drive.sizeGb, 1)) * 100))
  const planned = Math.max(0, Math.min(100 - used, ((drive.freeGb - after) / Math.max(drive.sizeGb, 1)) * 100))
  const headroom = Math.min(100, (drive.headroomGb / Math.max(drive.sizeGb, 1)) * 100)
  const low = after < drive.headroomGb
  return `
    <article class="storage-drive" data-kind="${esc(drive.kind)}">
      <div class="storage-drive-head">
        <strong>${esc(drive.letter)}:</strong>
        <span class="runtime-tag ${fastKind(drive.kind) ? 'storage-fast' : drive.kind === 'hdd' ? 'storage-slow' : ''}">${esc(kindLabel(drive.kind))}</span>
        ${drive.system ? `<span class="runtime-tag">${mx('System')}</span>` : ''}
      </div>
      <p class="runtime-detail">${esc(drive.model || drive.bus)}</p>
      <div class="storage-bar" role="img" aria-label="${esc(m('{0} GB free of {1} GB', drive.freeGb.toFixed(1), drive.sizeGb.toFixed(0)))}">
        <span class="storage-bar-used" style="width:${used.toFixed(1)}%"></span>
        <span class="storage-bar-plan" style="width:${planned.toFixed(1)}%"></span>
        <span class="storage-bar-headroom" style="width:${headroom.toFixed(1)}%" title="${esc(m('Always kept free: {0} GB', drive.headroomGb))}"></span>
      </div>
      <p class="runtime-detail ${low ? 'storage-warn' : ''}">${esc(m('{0} GB free now', drive.freeGb.toFixed(1)))}${
        after !== drive.freeGb ? ` · ${esc(m('{0} GB after the selected copies', after.toFixed(1)))}` : ''} · ${esc(m('keeps {0} GB free', drive.headroomGb))}</p>
    </article>`
}

function priorityLabel(item: Item): string {
  const level = item.priority === 3 ? mx('High') : item.priority === 2 ? mx('Medium') : mx('Low')
  const access = item.access === 'random' ? mx('random reads') : item.access === 'sequential' ? mx('sequential') : mx('mixed')
  return `<span class="runtime-tag storage-p${item.priority}">${level}</span> <small>${access}</small>`
}

function itemStatus(item: Item): string {
  if (item.managed === 'links') return `<span class="runtime-tag storage-fast">${mx('Linked to SSD')}</span>`
  if (item.fastCopy) return `<span class="runtime-tag storage-fast">${mx('Fast copy ready')}</span>`
  if (fastKind(item.driveKind)) return `<span class="runtime-tag storage-fast">${mx('On SSD')}</span>`
  return `<span class="runtime-tag storage-slow">${esc(kindLabel(item.driveKind))}</span>`
}

function renderItem(item: Item, targets: Drive[]): string {
  const placed = !!item.managed || !!item.fastCopy || fastKind(item.driveKind)
  const target = view.selected.get(item.rel)
  const options = targets.map(d => {
    const dir = `${d.letter}:\\VODKA-Fast`
    return `<option value="${esc(dir)}"${target === dir ? ' selected' : ''}>${esc(d.letter)}: ${esc(kindLabel(d.kind))}</option>`
  }).join('')
  return `
    <tr data-rel="${esc(item.rel)}">
      <td><input type="checkbox" class="storage-pick" aria-label="${esc(item.rel)}"${target ? ' checked' : ''}${placed || !targets.length || view.busy ? ' disabled' : ''}></td>
      <td><bdi>${esc(item.rel)}</bdi>${item.link ? ` <small class="runtime-detail" title="${esc(item.link)}">→ ${esc(item.link)}</small>` : ''}</td>
      <td>${formatBytes(item.bytes)}</td>
      <td>${priorityLabel(item)}</td>
      <td>${esc(item.drive)}: ${itemStatus(item)}</td>
      <td>${placed ? '' : `<select class="storage-target" aria-label="${esc(m('Target drive for {0}', item.rel))}"${!target || view.busy ? ' disabled' : ''}>${options}</select>`}</td>
    </tr>`
}

function renderCache(cache: CacheAdvice): string {
  const current = cache.currentGb == null ? m('Default (256 GB)') : m('{0} GB', cache.currentGb)
  return `
    <article class="runtime-row storage-cache">
      <div class="runtime-info">
        <div class="runtime-title-line"><h3 class="runtime-title">${mx('DirectStorage cache')}</h3>
          <span class="runtime-tag ${fastKind(cache.driveKind) ? 'storage-fast' : cache.driveKind === 'hdd' ? 'storage-slow' : ''}">${esc(cache.drive)}: ${esc(kindLabel(cache.driveKind))}</span></div>
        <p class="runtime-detail"><bdi>${esc(cache.dir)}</bdi></p>
        <p class="runtime-detail">${esc(m('Holds {0} GB of decoded textures · cap now {1} · recommended {2} GB (keeps {3} GB free on {4}:)',
          cache.storedGb.toFixed(1), current, cache.recommendedGb, cache.headroomGb, cache.drive))}</p>
        ${cache.warnings.map(w => `<p class="runtime-detail storage-warn">${esc(w)}</p>`).join('')}
        <p class="runtime-files-note">${mx('This cache holds decoded game textures, not shaders: moving it never rebuilds shaders. A new folder starts empty and fills again while you play.')}</p>
      </div>
      <div class="runtime-actions">
        <button type="button" class="btn sm" data-action="storage-cache-cap"${view.busy || cache.currentGb === cache.recommendedGb ? ' disabled' : ''}>${esc(m('Use {0} GB', cache.recommendedGb))}</button>
        <button type="button" class="btn sm" data-action="storage-cache-dir"${view.busy ? ' disabled' : ''}>${mx('Choose cache folder…')}</button>
        ${paths().dstorageCacheDir ? `<button type="button" class="btn sm ghost" data-action="storage-cache-dir-reset"${view.busy ? ' disabled' : ''}>${mx('Use the cache folder')}</button>` : ''}
      </div>
    </article>`
}

const TUNING_DEFAULTS: Tuning = {
  thinPriorityNormal: true, thinStreamYield: true, allocatorResets: false, memLog: false,
  hddReadCache: false, lightingSplitOff: true, giFineGrid: true, discordPresence: false, discordClientId: '',
}

function tuning(): Tuning {
  state.config.tuning = { ...TUNING_DEFAULTS, ...(state.config.tuning ?? {}) }
  return state.config.tuning
}

type Switch = { key: keyof Tuning; name: string; note: string }
const SWITCHES: Switch[] = [
  { key: 'thinPriorityNormal', name: 'List translators at normal priority', note: 'LARP_THIN_PRIORITY=normal. Fewer hitches on 6-core CPUs. On by default.' },
  { key: 'thinStreamYield', name: 'Fewer translators while streaming is busy', note: 'LARP_THIN_STREAM_YIELD=1. Fewer stalls while driving fast. On by default.' },
  { key: 'hddReadCache', name: 'Hard disk read cache', note: 'LARP_DSTORAGE_ARCHIVES=1. Keeps plain and zlib reads of files on hard disks in the DirectStorage cache (on the drive chosen above), so they are read from the SSD next time. Counts toward the cache cap.' },
  { key: 'lightingSplitOff', name: 'Dark interiors fix: no split lighting', note: 'LARP_LIGHTING_SPLIT=0. Stops indoor stripes, white wash and glitches in dark rooms that appeared with v0.7.4. On by default; may cost a little fps.' },
  { key: 'giFineGrid', name: 'Fine global illumination grid', note: 'Gives Low, Medium and High global illumination the grid of Ultra (skuza-oss/vodka#1123 by Jaerin): stops flickering indirect light indoors. Skipped automatically when the output is too large (native 4K). On by default.' },
  { key: 'allocatorResets', name: 'Retire command allocators', note: 'LARP_ALLOCATOR_RESETS=600. May lower memory over long sessions, but can cost frame time and cause bright eye-adaptation flashes. Off by default.' },
  { key: 'memLog', name: 'Memory log', note: 'LARP_MEM_LOG=1. Writes a memory line every 10 s to launcher.log, to find what grows. Off by default.' },
]

function renderTuning(): string {
  const tune = tuning()
  const workers = state.config.launch.pipelineWorkers ?? 0
  const options = [0, 2, 3, 4, 5, 6, 8, 10, 12].map(n =>
    `<option value="${n}"${n === workers ? ' selected' : ''}>${n ? n : esc(m('Auto'))}</option>`).join('')
  return `
    <section aria-labelledby="tuning-heading" class="storage-tuning">
      <div class="card-head"><h2 class="card-title" id="tuning-heading">${mx('Performance')}</h2></div>
      <p class="runtime-files-note">${mx('Every switch here is runtime-only: changing it never rebuilds shaders. Changes apply the next time you start the game.')}</p>
      ${SWITCHES.map(s => `
        <label class="storage-switch"><input type="checkbox" data-tuning="${s.key}"${tune[s.key] ? ' checked' : ''}${view.busy ? ' disabled' : ''}>
          <span><strong>${mx(s.name)}</strong><small>${mx(s.note)}</small></span></label>`).join('')}
      <label class="storage-switch"><span><strong>${mx('Shader compile threads')}</strong>
        <small>${mx('Prepare shaders (--jobs) and in-game compiling. Auto picks from the CPU and free memory; on 12 GB RAM 4 to 6 is a good manual choice.')}</small></span>
        <select id="tuning-workers">${options}</select></label>
      <label class="storage-switch"><input type="checkbox" data-tuning="discordPresence"${tune.discordPresence ? ' checked' : ''}>
        <span><strong>${mx('Discord Rich Presence')}</strong>
        <small>${mx('Shows "Playing GTA VI" and the elapsed time in Discord while the game runs. Needs a Discord application ID (create one free at discord.com/developers and paste its ID). Nothing happens when Discord is closed.')}</small></span></label>
      <label class="storage-switch"><span><strong>${mx('Discord application ID')}</strong></span>
        <input type="text" id="tuning-discord-id" inputmode="numeric" pattern="[0-9]*" maxlength="32" value="${esc(tune.discordClientId)}" placeholder="123456789012345678"></label>
    </section>`
}

async function changeTuning(target: HTMLElement): Promise<boolean> {
  if (target instanceof HTMLInputElement && target.dataset.tuning) {
    const key = target.dataset.tuning as keyof Tuning
    ;(tuning() as Record<string, unknown>)[key] = target.checked
  } else if (target instanceof HTMLSelectElement && target.id === 'tuning-workers') {
    state.config.launch.pipelineWorkers = Number(target.value) || 0
  } else if (target instanceof HTMLInputElement && target.id === 'tuning-discord-id') {
    tuning().discordClientId = target.value.replace(/\D/g, '').slice(0, 32)
  } else {
    return false
  }
  await saveConfig()
  return true
}
function renderProgress(): string {
  const p = view.progress
  if (!view.busy) return ''
  const pct = p && p.totalBytes ? Math.min(100, (p.doneBytes / p.totalBytes) * 100) : 0
  return `<div class="storage-progress" role="status">
      <span>${esc(view.busy)}${p ? ` · <bdi>${esc(p.rel)}</bdi> · ${formatBytes(p.doneBytes)} / ${formatBytes(p.totalBytes)}` : ''}</span>
      <progress max="100" value="${pct.toFixed(1)}"></progress>
    </div>`
}

function renderStorage(): string {
  const scan = view.scan
  const head = `
    <div class="card-head">
      <h2 class="card-title" id="storage-heading">${mx('Storage')}</h2>
      ${view.loading ? `<span class="runtime-detail" role="status">${mx('Checking drives…')}</span>` : ''}
      <button type="button" class="btn sm" data-action="storage-scan"${view.loading || view.busy ? ' disabled' : ''}>${mx(scan ? 'Scan again' : 'Scan drives')}</button>
    </div>`
  if (!scan) {
    return `<section aria-labelledby="storage-heading" id="storage-section" class="storage-section">${head}
      <p class="runtime-detail">${mx('Find the game files that cause the most hard disk reads and place them on a faster drive, keeping free space on every drive.')}</p>
      ${view.error ? `<p class="runtime-detail storage-warn" role="alert">${esc(view.error)}</p>` : ''}
    </section>${renderTuning()}`
  }
  const targets = scan.drives.filter(d => fastKind(d.kind))
  const selectedBytes = [...view.selected.keys()].reduce((sum, rel) => sum + (scan.items.find(i => i.rel === rel)?.bytes ?? 0), 0)
  const overflow = scan.drives.some(d => plannedFree(d) < d.headroomGb && [...view.selected.values()].some(v => v.startsWith(d.letter)))
  return `
    <section aria-labelledby="storage-heading" id="storage-section" class="storage-section">
      ${head}
      ${[...scan.warnings].map(w => `<p class="runtime-detail storage-warn">${esc(w)}</p>`).join('')}
      <div class="storage-drives">${scan.drives.map(renderDrive).join('')}</div>
      <fieldset class="storage-mode">
        <legend>${mx('How to place files')}</legend>
        <label><input type="radio" name="storage-mode" value="fast"${view.mode === 'fast' ? ' checked' : ''}${view.busy ? ' disabled' : ''}>
          <strong>${mx('Fast copies (recommended)')}</strong>
          <small>${mx('No administrator rights. VODKA reads the copy on the fast drive; the original stays on the hard disk for safety, so this does not free hard disk space. Delete the copies any time with Restore all.')}</small></label>
        <label><input type="radio" name="storage-mode" value="links"${view.mode === 'links' ? ' checked' : ''}${view.busy ? ' disabled' : ''}>
          <strong>${mx('Links (frees hard disk space)')}</strong>
          <small>${mx('The original is kept as .vodka-bak until you delete the backups, then replaced by a junction (folders) or a symbolic link (files; asks for administrator approval once unless Developer Mode is on).')}</small></label>
        <label class="storage-verify"><input type="checkbox" id="storage-verify-full"${view.verify === 'full' ? ' checked' : ''}${view.busy ? ' disabled' : ''}>
          ${mx('Compare every byte after copying (slower; size, date and spread samples are always compared)')}</label>
      </fieldset>
      <div class="storage-table-wrap">
        <table class="storage-table">
          <thead><tr><th></th><th>${mx('File or folder')}</th><th>${mx('Size')}</th><th>${mx('Streaming priority')}</th><th>${mx('Now on')}</th><th>${mx('Copy to')}</th></tr></thead>
          <tbody>${scan.items.map(item => renderItem(item, targets)).join('')}</tbody>
        </table>
      </div>
      ${!targets.length ? `<p class="runtime-detail">${mx('No SSD with free space above its headroom was found.')}</p>` : ''}
      <div class="storage-actions">
        <button type="button" class="btn sm" data-action="storage-plan"${view.busy || !scan.plan.length ? ' disabled' : ''}>${esc(m('Recommended plan ({0})', formatBytes(scan.planBytes)))}</button>
        <button type="button" class="btn sm primary" data-action="storage-apply"${view.busy || !view.selected.size || overflow ? ' disabled' : ''}>${esc(m('Copy {0} items ({1})', view.selected.size, formatBytes(selectedBytes)))}</button>
        <button type="button" class="btn sm" data-action="storage-restore"${view.busy || !scan.manifestEntries ? ' disabled' : ''}>${mx('Restore all')}</button>
        ${scan.backupsBytes ? `<button type="button" class="btn sm ghost" data-action="storage-cleanup"${view.busy ? ' disabled' : ''}>${esc(m('Delete backups ({0})', formatBytes(scan.backupsBytes)))}</button>` : ''}
        ${scan.core && scan.core.driveKind === 'hdd' && targets.length ? `<button type="button" class="btn sm" data-action="storage-move-core"${view.busy ? ' disabled' : ''}>${esc(m('Move VODKA core to {0}: ({1})', targets[0].letter, formatBytes(scan.core.bytes)))}</button>` : ''}
      </div>
      ${overflow ? `<p class="runtime-detail storage-warn" role="alert">${mx('The selection would leave a drive below its kept free space. Untick some items or choose another drive.')}</p>` : ''}
      ${renderProgress()}
      ${renderCache(scan.cache)}
      ${view.error ? `<p class="runtime-detail storage-warn" role="alert">${esc(view.error)}</p>` : ''}
    </section>
    ${renderTuning()}`
}

async function scanStorage(): Promise<void> {
  view.loading = true
  view.error = ''
  views.renderPane()
  try {
    view.scan = await invoke<Scan>('storage_scan', { config: state.config })
    for (const rel of [...view.selected.keys()]) {
      if (!view.scan.items.some(i => i.rel === rel && !i.managed && !i.fastCopy)) view.selected.delete(rel)
    }
  } catch (error) {
    view.error = String(error)
  } finally {
    view.loading = false
    views.renderPane()
  }
}

async function useOutcome(outcome: Outcome, verb: string): Promise<void> {
  state.config = outcome.config
  await saveConfig()
  const failed = outcome.failed.map(([rel, why]) => `${rel}: ${why}`).join(' · ')
  setNotice(failed ? m('{0} {1} items; failed: {2}', verb, outcome.done.length, failed) : m('{0} {1} items.', verb, outcome.done.length), !!failed)
}

async function withBusy(label: string, work: () => Promise<void>): Promise<void> {
  if (view.busy) return
  view.busy = label
  view.progress = null
  view.error = ''
  views.renderPane()
  try {
    await work()
  } catch (error) {
    view.error = String(error)
    setNotice(String(error), true)
  } finally {
    view.busy = ''
    view.progress = null
    await scanStorage()
  }
}

async function runStorageAction(name: string): Promise<void> {
  const scan = view.scan
  switch (name) {
    case 'storage-scan':
      await scanStorage()
      break
    case 'storage-plan':
      if (!scan) break
      view.selected = new Map(scan.plan.map(p => [p.rel, p.targetDir]))
      views.renderPane()
      break
    case 'storage-apply': {
      if (!scan || !view.selected.size) break
      const picks: Pick[] = [...view.selected].map(([rel, targetDir]) => ({ rel, targetDir, bytes: scan.items.find(i => i.rel === rel)?.bytes ?? 0 }))
      const list = picks.map(p => `<li><bdi>${esc(p.rel)}</bdi> → <bdi>${esc(p.targetDir)}</bdi> (${formatBytes(p.bytes)})</li>`).join('')
      const body = `<p>${view.mode === 'fast'
        ? mx('Copies are verified (size, date and data) before VODKA uses them. The originals stay where they are.')
        : mx('Each copy is verified, then the original is renamed to .vodka-bak and replaced by a link. Keep the backups until you have tested the game.')}</p><ul>${list}</ul>`
      if (!await confirmAction(mx('Copy game files to faster drives'), body, mx('Copy'))) break
      await withBusy(mx('Copying'), async () => {
        const outcome = await invoke<Outcome>('storage_apply', { config: state.config, picks, mode: view.mode, verify: view.verify })
        view.selected.clear()
        await useOutcome(outcome, m('Placed'))
      })
      break
    }
    case 'storage-restore':
      if (!await confirmAction(mx('Restore all'), `<p>${mx('Fast copies are deleted and linked files moved back to their original place. Originals are never deleted.')}</p>`, mx('Restore'))) break
      await withBusy(mx('Restoring'), async () => {
        await useOutcome(await invoke<Outcome>('storage_restore_all', { config: state.config }), m('Restored'))
      })
      break
    case 'storage-cleanup':
      if (!scan || !await confirmAction(mx('Delete backups'),
        `<p>${esc(m('Deletes the .vodka-bak originals ({0}) of linked files. Do this only after the game ran well; Restore all then copies the files back from the fast drive.', formatBytes(scan.backupsBytes)))}</p>`,
        mx('Delete backups'))) break
      await withBusy(mx('Deleting backups'), async () => {
        const freed = await invoke<number>('storage_cleanup_backups')
        setNotice(m('Freed {0}.', formatBytes(freed)))
      })
      break
    case 'storage-move-core': {
      const target = scan?.drives.find(d => fastKind(d.kind))
      if (!scan?.core || !target) break
      const folder = `${target.letter}:\\`
      if (!await confirmAction(mx('Move the VODKA core'),
        `<p>${esc(m('Copies {0} to {1}VODKA (without its data, cache and logs folders) and starts the game from there. The old folder is kept.', scan.core.path, folder))}</p>`,
        mx('Copy'))) break
      await withBusy(mx('Copying the core'), async () => {
        state.config = await invoke<Config>('storage_move_core', { config: state.config, target: folder })
        await saveConfig()
        setNotice(m('The VODKA core now runs from {0}VODKA.', folder))
      })
      break
    }
    case 'storage-cache-cap':
      if (!scan) break
      state.config.launch.dstorageCacheGb = scan.cache.recommendedGb
      await saveConfig()
      setNotice(m('DirectStorage cache cap set to {0} GB.', scan.cache.recommendedGb))
      await scanStorage()
      break
    case 'storage-cache-dir': {
      const picked = await open({ directory: true, title: m('Folder for the DirectStorage cache (choose an SSD)') })
      if (typeof picked !== 'string' || !picked) break
      paths().dstorageCacheDir = picked
      await saveConfig()
      await scanStorage()
      break
    }
    case 'storage-cache-dir-reset':
      paths().dstorageCacheDir = ''
      await saveConfig()
      await scanStorage()
      break
  }
}

function mountStorage(): void {
  const section = document.getElementById('storage-section')
  if (!section) return
  if (!listening) {
    listening = true
    void listen<Progress>('storage-progress', event => {
      view.progress = event.payload
      const bar = document.querySelector<HTMLElement>('.storage-progress')
      if (bar) bar.outerHTML = renderProgress()
    })
  }
  section.onchange = event => {
    const target = event.target as HTMLElement
    if (target.closest('.storage-tuning')) {
      void changeTuning(target)
      return
    }
    if (target instanceof HTMLInputElement && target.name === 'storage-mode') {
      view.mode = target.value === 'links' ? 'links' : 'fast'
      return
    }
    if (target instanceof HTMLInputElement && target.id === 'storage-verify-full') {
      view.verify = target.checked ? 'full' : 'sample'
      return
    }
    const row = target.closest<HTMLElement>('tr[data-rel]')
    const rel = row?.dataset.rel
    if (!rel || !view.scan) return
    if (target instanceof HTMLInputElement && target.classList.contains('storage-pick')) {
      if (target.checked) {
        const planned = view.scan.plan.find(p => p.rel === rel)?.targetDir
        const first = view.scan.drives.find(d => fastKind(d.kind))
        if (planned || first) view.selected.set(rel, planned ?? `${first!.letter}:\\VODKA-Fast`)
      } else {
        view.selected.delete(rel)
      }
      views.renderPane()
    } else if (target instanceof HTMLSelectElement && target.classList.contains('storage-target')) {
      view.selected.set(rel, target.value)
      views.renderPane()
    }
  }
  const tuningPanel = document.querySelector<HTMLElement>('.storage-tuning')
  if (tuningPanel) tuningPanel.onchange = event => { void changeTuning(event.target as HTMLElement) }
  if (!view.scan && !view.loading && !view.error && state.config.paths.gameDir) void scanStorage()
}

export { mountStorage, renderStorage, runStorageAction }
