import { useEffect, useState } from 'react'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Button } from '@/components/ui/button'

export function TitleBar() {
  const [maximized, setMaximized] = useState(false)
  // The browser preview has no Tauri window; only the desktop shell does.
  const appWindow = isTauri() ? getCurrentWindow() : null

  useEffect(() => {
    if (!appWindow) return
    let stop: (() => void) | undefined
    const sync = () => void appWindow.isMaximized().then(setMaximized).catch(() => {})
    sync()
    void appWindow.onResized(sync).then((fn) => { stop = fn }).catch(() => {})
    return () => stop?.()
  }, [appWindow])

  return (
    <header data-tauri-drag-region className="flex h-9 shrink-0 items-center gap-2 border-b bg-background px-1.5 select-none">
      <span data-tauri-drag-region className="flex items-center gap-2 text-sm text-muted-foreground">
        <svg viewBox="0 0 16 16" className="size-4" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.2">
          {[1.8, 4.6, 7.2].map((r) => <circle key={r} cx="8" cy="8" r={r} />)}
        </svg>
        Diffuse
      </span>
      <div className="flex-1" data-tauri-drag-region />
      <div className="flex h-full self-stretch">
        <Button variant="ghost" size="icon" className="size-11 rounded-none" aria-label="Minimize" onClick={() => void appWindow?.minimize()}>
          <svg viewBox="0 0 10 10" className="size-2.5" aria-hidden="true"><path d="M0 5h10" stroke="currentColor" fill="none" /></svg>
        </Button>
        <Button variant="ghost" size="icon" className="size-11 rounded-none" aria-label={maximized ? 'Restore' : 'Maximize'}
          onClick={() => void appWindow?.toggleMaximize()}>
          <svg viewBox="0 0 10 10" className="size-2.5" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>
        </Button>
        <Button variant="ghost" size="icon" className="size-11 rounded-none hover:bg-destructive hover:text-white" aria-label="Close"
          onClick={() => void appWindow?.close()}>
          <svg viewBox="0 0 10 10" className="size-2.5" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" fill="none" /></svg>
        </Button>
      </div>
    </header>
  )
}
