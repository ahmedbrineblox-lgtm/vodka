// Ray tracing level (Graphics mod by أحمد معلش (AhmedM3lsh), on VODKA by skuza).
//
// VODKA always runs hardware ray tracing (`LARP_RT=hardware`): the title
// lights its world with ray-traced global illumination, and its "RT off"
// mode (rays against an empty structure) broke indoor lighting and bloom,
// so VODKA removed it (CHANGELOG 0.4.5, 0.5.2). This control therefore
// never turns ray tracing off: it sets the title's own ray tracing levels
// (larp-game `settings.rs`, [untested] page), and "Off" is the lowest safe
// level. `reflection_quality` is left alone: a crash was reported after
// changing it during play.
import { setNotice } from './feedback'
import { applyPreset } from './graphics-presets'
import { m, mx } from './mod-i18n'
import { settingValue } from './render'
import { state } from './state'
import { esc } from './ui'
import { views } from './views'

const KEYS = [
  'rt_directional_shadows',
  'rt_local_shadows',
  'rt_dynamic_shadows',
  'rt_lod_light_shadows',
  'bvh_quality',
  'global_illumination_quality',
] as const

type Key = (typeof KEYS)[number]
type Level = { id: string; name: string; values: Record<Key, string> }

const all = (quality: string, switches: string): Record<Key, string> => ({
  rt_directional_shadows: quality,
  // Local RT shadows above low make flickering dark blocks indoors (skuza-oss/vodka#1601).
  rt_local_shadows: quality === 'default' ? 'default' : 'low',
  rt_dynamic_shadows: switches,
  rt_lod_light_shadows: switches,
  bvh_quality: quality,
  global_illumination_quality: quality,
})

const LEVELS: Level[] = [
  { id: 'default', name: 'Game default', values: all('default', 'default') },
  // The lowest levels the title offers, RT dynamic and distant-light shadows off.
  { id: 'off', name: 'Off (safe minimum)', values: all('low', 'off') },
  { id: 'low', name: 'Low', values: all('low', 'on') },
  { id: 'medium', name: 'Medium', values: all('medium', 'on') },
  { id: 'high', name: 'High', values: all('high', 'on') },
  // Ultra global illumination traces reflections at full resolution (a PC-only path).
  { id: 'ultra', name: 'Ultra', values: all('ultra', 'on') },
]

function currentLevel(): Level | undefined {
  return LEVELS.find(level => KEYS.every(key => settingValue(key) === level.values[key]))
}

/** The Play page row: one segmented control and what the level means. */
export function renderRtRow(): { label: string; hint: string; control: string } {
  const current = currentLevel()
  const entry = current ?? LEVELS[0]
  const buttons = LEVELS.map(level => `
    <button type="button" class="seg-btn" role="radio" id="rt-level-${level.id}" data-action="rt-level"
      data-level="${level.id}" aria-checked="${level === current}" tabindex="${level === entry ? 0 : -1}"
      ${state.process?.active ? ' disabled' : ''}>${mx(level.name)}</button>`).join('')
  const notes = [m('The game lights its world with ray-traced global illumination: switching ray tracing off entirely breaks indoor lighting, so Off keeps the lowest safe ray tracing level.')]
  if (current?.id === 'ultra') notes.push(m('Ultra traces reflections at full resolution, a PC-only path: heavy on video memory.'))
  notes.push(m('Applies at the next start. Untested title settings: if something looks wrong, choose Game default.'))
  return {
    label: m('Ray tracing'),
    hint: current ? m('Ray tracing: {0}', m(current.name)) : m('Ray tracing: {0}', m('Custom mix')),
    control: `<div class="segmented rt-level" role="radiogroup" aria-label="${mx('Ray tracing')}">${buttons}</div>
      <small class="rt-warning">${notes.map(esc).join(' ')}</small>`,
  }
}

export function applyRtLevel(id: string): void {
  const level = LEVELS.find(item => item.id === id)
  if (!level || state.hardwarePending) return
  applyPreset({ launch: {}, settings: { ...level.values } }, m('Ray tracing: {0}', m(level.name)))
  setNotice(m('Ray tracing: {0}', m(level.name)))
  views.refreshSettingsViewPreservingFocus()
}
