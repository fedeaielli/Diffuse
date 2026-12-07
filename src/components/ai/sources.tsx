import { FileTextIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'

export interface SourceItem {
  index: number
  chunkId: number
  projectId: number
  project: string
  path: string
  locator: string
  text: string
}

// AI Elements pattern: Sources = the files a reply drew from.
export function Sources({ items, onSelect }: { items: SourceItem[]; onSelect: (source: SourceItem) => void }) {
  if (!items.length) return <p className="text-xs text-muted-foreground">Sources for the next answer appear here.</p>
  return (
    <ol className="space-y-1">
      {items.map((source) => (
        <li key={`${source.chunkId ?? source.index}-${source.path}`}>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-auto w-full flex-col items-start gap-0.5 p-2 text-left"
            onClick={() => onSelect(source)}
          >
            <span className="flex w-full items-center gap-1.5 text-sm">
              <FileTextIcon className="size-3.5 shrink-0" />
              <span className="truncate">[{source.index}] {source.path.split('/').at(-1)}</span>
            </span>
            <span className="w-full truncate pl-5 text-xs text-muted-foreground">
              {source.project} · {source.locator}
            </span>
          </Button>
        </li>
      ))}
    </ol>
  )
}
