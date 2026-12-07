// Diffuse theme helpers. Palette lives in src/index.css (shadcn CSS variables).
import { accentTokens } from './color'

export const THEMES = [
  { id: 'dark', label: 'Dark' },
  { id: 'vs', label: 'Light' },
  { id: 'hc-black', label: 'High contrast' },
] as const

export type ThemeId = (typeof THEMES)[number]['id']

export function applyTheme(theme: string) {
  const root = document.documentElement
  root.dataset.theme = theme
  root.classList.toggle('dark', theme !== 'vs')
  root.classList.toggle('hc-black', theme === 'hc-black')
}

// shadcn stores surfaces as oklch; colour maths needs hex, so use the matching
// literal from index.css (ponytail: update here when the palette changes).
function surfaceForTheme() {
  const theme = document.documentElement.dataset.theme
  return theme === 'hc-black' ? '#000000' : theme === 'vs' ? '#ffffff' : '#262626'
}

export function applyAccent(accent: string) {
  const root = document.documentElement.style
  if (!accent) return
  const light = document.documentElement.dataset.theme === 'vs'
  const tokens = accentTokens(accent, surfaceForTheme(), light)
  if (!tokens) return
  root.setProperty('--primary', accent)
  root.setProperty('--primary-foreground', tokens.on)
  root.setProperty('--ring', accent)
  root.setProperty('--sidebar-primary', accent)
  root.setProperty('--sidebar-primary-foreground', tokens.on)
  root.setProperty('--sidebar-ring', accent)
}
