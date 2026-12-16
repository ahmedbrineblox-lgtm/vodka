// Credits dialog (rail link under Ko-fi). VODKA's name and author stay as
// they are everywhere else; this dialog only adds who modified this build
// and what changed, as GPL-3.0 section 5(a) asks of modified versions.
import { invoke } from '@tauri-apps/api/core'
import { m } from './mod-i18n'
import { esc } from './ui'

import './pages/storage.css'

/** The modifier's display name, kept exactly as written (do not translate). */
const MODIFIER = 'أحمد معلش (AhmedM3lsh)'
const MODIFIED_ON = '2026-12-16'

/** Pull requests ported into this build, with their authors (credits). */
const PORTS: [string, string, string][] = [
  ['3600', 'VGLALALA', 'owned-copy slab growth on small cards'],
  ['2886', 'fantastic-candy', 'descriptor heap snapshot leak'],
  ['3521', 'HombaGay420', 'stream pool budget on 8 GB cards'],
  ['3233', 'Foam0', '64 MiB warm pool on 16 GB PCs'],
  ['1588', 'marquezinii', 'title idle threads above the driver compiler'],
  ['2693', 'Agellar', 'fewer speculative quad variants on replay'],
  ['3588', 'andrewpozdnakov7-jpg', 'NV compiler throttle runtime-only (+ 7b2b890 tests)'],
  ['3507', 'PappyVanPoodle', 'warm manifest kept across runtime settings'],
  ['3318', 'Koaio', 'three DirectStorage workers on 12-thread CPUs'],
  ['3656', 'amazedturnip', 'logging flush after errors'],
  ['3624', 'amazedturnip', 'loader stub freed on failure'],
  ['3633', 'amazedturnip', 'translator cap on 8C/16T'],
  ['3630', 'VGLALALA', 'growing pools in the memory summary'],
  ['3618', 'VGLALALA', 'texture event readers spread'],
  ['3617', 'VGLALALA', 'shader compile threads option'],
  ['3342', 'BUZZARDGTA', 'WDDM residency priorities (port of larp #1450)'],
  ['2048', 'fantastic-candy', 'streamed pipeline history'],
  ['3427', 'fantastic-candy', 'idle mip read buffers released'],
  ['3020', 'fantastic-candy', 'idle upload arenas released'],
  ['2800', 'fantastic-candy', 'oversized texture buffers released'],
  ['2892', 'fantastic-candy', 'stale ray tracing instance tables released'],
  ['1480', 'fladit123', 'hard disk read cache'],
  ['1123', 'Jaerin', 'fine global illumination grid (with a resolution guard after LumiFix by bunniejin-joker)'],
]

export function showCredits(): Promise<void> {
  const dialog = document.createElement('dialog')
  dialog.className = 'save-confirm credits-dialog'
  dialog.setAttribute('aria-labelledby', 'credits-heading')
  dialog.innerHTML = `
    <h2 id="credits-heading">${esc(m('Credits'))}</h2>
    <dl>
      <div>
        <dt>${esc(m('Original launcher & core'))}</dt>
        <dd><strong>VODKA</strong> ${esc(m('by'))} <strong>skuza</strong> (github.com/skuza-oss/vodka),
          ${esc(m('based on'))} <code>larp</code> (LarpCity, github.com/larpcity/larp).
          ${esc(m('License: GPL-3.0-or-later.'))}</dd>
        <dd class="credits-links">
          <button type="button" class="btn sm" data-credit-link="vodka-source">${esc(m('VODKA source'))}</button>
          <button type="button" class="btn sm" data-credit-link="larp-source">${esc(m('larp source'))}</button>
          <button type="button" class="btn sm" data-credit-link="kofi">${esc(m('Support VODKA'))}</button>
        </dd>
      </div>
      <div>
        <dt>${esc(m('Modified by'))}</dt>
        <dd dir="auto"><bdi><strong>${esc(MODIFIER)}</strong></bdi></dd>
      </div>
      <div>
        <dt>${esc(m('Changes in this modified version ({0})', MODIFIED_ON))}</dt>
        <dd><ul>
          <li>${esc(m('Multi-Drive Storage Manager & HDD Optimization: verified fast copies on SSDs (LARP_FAST_DIRS), optional links, restore all, DirectStorage cache folder and a safe automatic cache cap.'))}</li>
          <li>${esc(m('Graphics Presets (Very Low to Ultra) & Ray Tracing Controls.'))}</li>
        </ul></dd>
      </div>
      <div>
        <dt>${esc(m('Community fixes included (open pull requests to skuza-oss/vodka, GPL-3.0-or-later)'))}</dt>
        <dd><ul class="credits-ports">${PORTS.map(([pr, who, what]) => `<li><bdi>#${esc(pr)}</bdi> · <bdi>@${esc(who)}</bdi> · ${esc(what)}</li>`).join('')}</ul></dd>
      </div>
    </dl>
    <p role="alert" class="runtime-detail"></p>
    <form method="dialog" class="version-actions">
      <button class="btn sm primary" value="close" autofocus>${esc(m('Close'))}</button>
    </form>`
  for (const button of dialog.querySelectorAll<HTMLButtonElement>('button[data-credit-link]')) {
    button.onclick = async () => {
      try {
        await invoke('open_link', { name: button.dataset.creditLink })
      } catch (error) {
        const message = dialog.querySelector<HTMLElement>('[role="alert"]')
        if (message) message.textContent = String(error)
      }
    }
  }
  document.body.append(dialog)
  return new Promise(resolve => {
    dialog.addEventListener('close', () => {
      dialog.remove()
      resolve()
    }, { once: true })
    dialog.showModal()
  })
}
