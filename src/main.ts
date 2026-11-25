import { mount } from 'svelte'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import './app.css'
import App from './App.svelte'
import { logLine } from './lib/stores/toasts.svelte'

// With the devtools closed a UI crash leaves nothing behind: keep the line.
window.addEventListener('error', (event) => {
  logLine('error', `ui: ${event.message}`)
})
window.addEventListener('unhandledrejection', (event) => {
  logLine('error', `ui: ${String(event.reason)}`)
})

const app = mount(App, {
  target: document.getElementById('app')!,
})

// Hidden until the first paint so no white flash shows. The timer keeps a JS
// failure from hiding the app forever.
if (isTauri()) {
  requestAnimationFrame(() => void getCurrentWindow().show().catch(() => {}))
  setTimeout(() => void getCurrentWindow().show().catch(() => {}), 1500)
}

export default app
