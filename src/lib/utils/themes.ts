// Diffuse theme helpers. Tokens live in src/app.css.
import { accentTokens } from './color'

export const THEMES = [
  { id: 'dark', label: 'Dark' },
  { id: 'vs', label: 'Light' },
  { id: 'hc-black', label: 'High contrast' },
] as const

export type ThemeId = (typeof THEMES)[number]['id']

export function applyTheme(theme: string) {
  document.documentElement.dataset.theme = theme
}

export function surfaceForTheme() {
  const surface = getComputedStyle(document.documentElement)
    .getPropertyValue('--surface-1')
    .trim()
  return surface || '#23211e'
}

export function applyAccent(accent: string) {
  const root = document.documentElement.style
  if (!accent) {
    root.removeProperty('--accent')
    root.removeProperty('--accent-fg')
    root.removeProperty('--on-accent')
    return
  }
  const light = document.documentElement.dataset.theme === 'vs'
  const tokens = accentTokens(accent, surfaceForTheme(), light)
  if (!tokens) return
  root.setProperty('--accent', accent)
  root.setProperty('--accent-fg', tokens.fg)
  root.setProperty('--on-accent', tokens.on)
}
