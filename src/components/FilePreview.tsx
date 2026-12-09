import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { ExternalLinkIcon } from 'lucide-react'
import { useStore } from '@/stores/reactive'
import { ui, closeFilePreview } from '@/stores/ui'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { ScrollArea } from '@/components/ui/scroll-area'

interface Preview { text: string; pages?: string[]; truncated?: boolean; noText?: boolean }

export function FilePreview() {
  useStore(ui)
  const target = ui.filePreview
  const [preview, setPreview] = useState<Preview | null>(null)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!target) return
    let active = true
    setPreview(null)
    setError('')
    void invoke<Preview>('file_preview', { projectId: target.projectId, relPath: target.relPath })
      .then((result) => { if (active) setPreview(result) })
      .catch((cause) => { if (active) setError(String(cause)) })
    return () => { active = false }
  }, [target?.projectId, target?.relPath])

  return (
    <Dialog open={target !== null} onOpenChange={(next) => { if (!next) closeFilePreview() }}>
      <DialogContent className="max-w-3xl" blurred={false}>
        <DialogHeader><DialogTitle className="truncate">{target?.relPath ?? 'Preview'}</DialogTitle></DialogHeader>
        <ScrollArea className="h-[60vh]">
          {error ? <p className="text-sm text-destructive">{error}</p>
            : !preview ? <div className="space-y-2"><Skeleton className="h-4 w-full" /><Skeleton className="h-4 w-5/6" /><Skeleton className="h-4 w-4/6" /></div>
              : <pre className="whitespace-pre-wrap break-words text-xs leading-relaxed">
                  {preview.pages?.length ? preview.pages.join('\n\n') : preview.text}
                  {preview.truncated ? '\n\n… truncated at 256 KB' : ''}
                  {preview.noText ? '\n\nThis file has no extractable text (OCR is unavailable).' : ''}
                </pre>}
        </ScrollArea>
        <DialogFooter>
          <Button variant="outline" onClick={() => target && void invoke('file_open', { projectId: target.projectId, relPath: target.relPath })}>
            <ExternalLinkIcon /> Open externally
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
