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
