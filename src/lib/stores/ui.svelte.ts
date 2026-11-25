export const THEMES = ['cairn-dark', 'vs', 'hc-black'] as const
export type Theme = (typeof THEMES)[number]

export const ui = $state({
  theme: 'cairn-dark' as Theme,
  accent: '',
  sidebarOpen: true,
  rightOpen: true,
  sidebarWidth: 240,
  rightWidth: 340,
  activeView: 'chats' as 'chats' | 'projects' | 'files',
  settingsOpen: false,
  paletteOpen: false,
})

/** cairn-dark is the :root default; the other two map to GitPad's theme ids. */
export function applyTheme(theme: Theme, accent = '') {
  document.documentElement.dataset.theme = theme === 'vs' ? 'vs' : theme === 'hc-black' ? 'hc-black' : ''
  if (accent) document.documentElement.style.setProperty('--accent', accent)
  else document.documentElement.style.removeProperty('--accent')
}
