import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Spinner } from '@/components/ui/spinner'
import { BrainIcon, ChevronRightIcon } from 'lucide-react'

// AI Elements pattern: Reasoning = the thinking a turn exposes while streaming.
export function Reasoning({ text, running }: { text: string; running?: boolean }) {
  if (!text && !running) return null
  return (
    <Collapsible defaultOpen={running} className="rounded-md border bg-muted/30 text-sm">
      <CollapsibleTrigger className="flex w-full items-center gap-2 p-2 text-left text-muted-foreground hover:text-foreground">
        {running ? <Spinner /> : <BrainIcon className="size-4" />}
        <span>{running ? 'Thinking…' : 'Reasoning'}</span>
        <ChevronRightIcon className="ml-auto size-4 transition-transform [[data-open]>&]:rotate-90" />
      </CollapsibleTrigger>
      <CollapsibleContent className="whitespace-pre-wrap border-t p-2 text-xs leading-relaxed">
        {text}
      </CollapsibleContent>
    </Collapsible>
  )
}
