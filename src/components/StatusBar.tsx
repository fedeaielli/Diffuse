import { useEffect, useState } from 'react'
import { useStore } from '@/stores/reactive'
import { settings } from '@/stores/settings'
import { indexState } from '@/stores/index'
import { getActiveProject, projects } from '@/stores/projects'
import { openSettings } from '@/stores/ui'
import { Button } from '@/components/ui/button'
import { Separator } from '@/components/ui/separator'
import { Kbd } from '@/components/ui/kbd'

function clock(seconds: number) {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}

export function StatusBar() {
  useStore(settings)
  useStore(indexState)
  useStore(projects)
  const [elapsed, setElapsed] = useState(0)
  const project = getActiveProject()

  useEffect(() => {
    if (indexState.status !== 'indexing') return
    const started = indexState.startedAt ?? Date.now()
    const tick = () => setElapsed(Math.floor((Date.now() - started) / 1000))
    tick()
    const handle = setInterval(tick, 1000)
    return () => clearInterval(handle)
  }, [indexState.status])

  return (
    <footer className="flex h-7 shrink-0 items-center gap-3 border-t bg-background px-3 text-xs text-muted-foreground">
      <span className="truncate">{project?.name ?? 'No project'}</span>
      <Separator orientation="vertical" className="h-3" />
      <span>{indexState.status}{indexState.status === 'indexing' ? ` ${clock(elapsed)}` : ''}</span>
      <Separator orientation="vertical" className="h-3" />
      <span className="truncate">{settings.value.provider.model || 'No model'}</span>
      <Separator orientation="vertical" className="h-3" />
      <span>{indexState.modelReady ? 'Embeddings ready' : 'Keyword fallback'}</span>
      <span className="ml-auto">{settings.value.indexing.watch ? 'Watcher on' : 'Watcher off'}</span>
      <Button variant="ghost" size="sm" className="h-6 px-2 text-xs" onClick={() => openSettings('appearance')}>
        Settings <Kbd>Ctrl+,</Kbd>
      </Button>
    </footer>
  )
}
