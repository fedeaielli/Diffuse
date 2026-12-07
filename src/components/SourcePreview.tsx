import { useStore } from '@/stores/reactive'
import { ui, closePreview } from '@/stores/ui'
import { askAboutFile } from '@/stores/chats'
import { pushToast } from '@/stores/toasts'
import { invoke } from '@tauri-apps/api/core'
import { ExternalLinkIcon } from 'lucide-react'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { Badge } from '@/components/ui/badge'
import { ScrollArea } from '@/components/ui/scroll-area'

// Sources are data: the citation already carries the snippet to display.
export function SourcePreview() {
  useStore(ui)
  const citation = ui.preview

  return (
    <Dialog open={citation !== null} onOpenChange={(next) => { if (!next) closePreview() }}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle className="truncate">{citation?.path ?? 'Source'}</DialogTitle>
          <p className="text-xs text-muted-foreground">{citation?.project} · {citation?.locator}</p>
        </DialogHeader>
        <div className="flex flex-wrap gap-2">
          {citation && <Badge variant={citation.validated ? 'default' : 'secondary'}>
            {citation.validated ? 'Validated citation' : 'Retrieved source'}
          </Badge>}
          {citation?.projectId === 0 && <Badge variant="outline">Source no longer available</Badge>}
        </div>
        <ScrollArea className="h-64 rounded-md border bg-muted/20 p-3">
          <pre className="whitespace-pre-wrap break-words text-xs leading-relaxed">{citation?.text}</pre>
        </ScrollArea>
        {citation && citation.projectId !== 0 && (
          <DialogFooter>
            <Button variant="outline" onClick={() => void invoke('file_open', {
              projectId: citation.projectId,
              relPath: citation.path,
            }).catch((error) => pushToast(String(error), 'error', 'app'))}><ExternalLinkIcon /> Open file</Button>
            <Button onClick={() => void askAboutFile(citation.projectId, citation.path)}>Ask about this file</Button>
          </DialogFooter>
        )}
      </DialogContent>
    </Dialog>
  )
}
