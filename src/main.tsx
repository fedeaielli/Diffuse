import { createRoot } from 'react-dom/client'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import App from './App'
import { logLine } from './stores/toasts'
import './index.css'

// With the devtools closed a UI crash leaves nothing behind: keep the line.
window.addEventListener('error', (event) => {
  logLine('error', `ui: ${event.message}`)
})
window.addEventListener('unhandledrejection', (event) => {
  logLine('error', `ui: ${String(event.reason)}`)
})

createRoot(document.getElementById('app')!).render(<App />)

// Hidden until the first paint so no white flash shows. The timer keeps a JS
// failure from hiding the app forever.
if (isTauri()) {
  requestAnimationFrame(() => void getCurrentWindow().show().catch(() => {}))
  setTimeout(() => void getCurrentWindow().show().catch(() => {}), 1500)
}
