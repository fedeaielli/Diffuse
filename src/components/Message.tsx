import { useEffect, useMemo, useRef, useState } from 'react'
import { CheckIcon, CopyIcon, RotateCcwIcon, Trash2Icon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { AssistantMessage, UserMessage } from '@/components/ai/message'
import { Reasoning } from '@/components/ai/reasoning'
import { ThinkingOrb } from '@/components/ThinkingOrb'
import type { ChatMessage } from '@/stores/chats'
import { citationsOf } from '@/stores/chats'
import { externalHref, highlightCode, renderMarkdown } from '@/lib/utils/markdown'
import { formatDuration } from '@/lib/utils/format'
import { confirmDialog } from '@/stores/confirm'
import { pushToast } from '@/stores/toasts'
import { openExternal } from '@/lib/utils/open'

function Action({ label, onClick, children }: { label: string; onClick: () => void; children: React.ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger render={
        <Button type="button" variant="ghost" size="icon-sm" aria-label={label} onClick={onClick}>{children}</Button>
      } />
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
}

export function Message({
  message,
  streaming,
  phase,
  onRegenerate,
  onDelete,
  onCitation,
}: {
  message: ChatMessage
  streaming?: boolean
  phase?: 'thinking' | 'searching' | 'processing' | 'writing' | null
  onRegenerate?: () => void
  onDelete?: () => void
  onCitation?: (chunkId: number) => void
}) {
  const [copied, setCopied] = useState(false)
  const body = useRef<HTMLDivElement>(null)
  const html = useMemo(
    () => renderMarkdown(message.content || (streaming ? '…' : '')),
    [message.content, streaming],
  )

  useEffect(() => {
    if (body.current && message.role === 'assistant') highlightCode(body.current)
  }, [message.content, message.role])

  async function copy() {
    try {
      await navigator.clipboard.writeText(message.content)
      setCopied(true)
      pushToast('Copied to clipboard.', 'success', 'app')
      setTimeout(() => setCopied(false), 2000)
    } catch {
      pushToast('Clipboard unavailable.', 'warning', 'app')
    }
  }

  function onClick(event: React.MouseEvent<HTMLDivElement>) {
    const href = externalHref(event.target)
    if (href) {
      event.preventDefault()
      void confirmDialog({
        title: 'Open this link?',
        message: href,
        kind: 'info',
        confirmLabel: 'Open in browser',
      }).then((ok) => { if (ok) void openExternal(href) })
      return
    }
    const marker = (event.target as HTMLElement).closest<HTMLElement>('[data-citation]')
    const index = Number(marker?.dataset.citation)
    const citation = citationsOf(message)[index - 1]
    if (citation && onCitation) onCitation(citation.chunkId)
  }

  if (message.role === 'user') {
    return (
      <UserMessage footer={
        onDelete && <Action label="Delete message" onClick={onDelete}><Trash2Icon /></Action>
      }>
        {message.content}
      </UserMessage>
    )
  }

  const citations = citationsOf(message)
  // Markers are data-citation=\"n\" in the sanitized HTML; open the nth source.
  const footer = (
    <>
      <Action label={copied ? 'Copied' : 'Copy'} onClick={() => void copy()}>
        {copied ? <CheckIcon /> : <CopyIcon />}
      </Action>
      {onRegenerate && <Action label="Regenerate" onClick={onRegenerate}><RotateCcwIcon /></Action>}
      {onDelete && <Action label="Delete message" onClick={onDelete}><Trash2Icon /></Action>}
    </>
  )

  return (
    <AssistantMessage footer={footer}>
      {message.reasoning && <Reasoning text={message.reasoning} running={streaming && phase === 'processing'} />}
      {streaming && phase && phase !== 'writing' && <ThinkingOrb phase={phase} />}
      <div
        ref={body}
        className="prose prose-sm dark:prose-invert max-w-none text-sm leading-relaxed [&_.citation-marker]:mx-0.5 [&_.citation-marker]:rounded [&_.citation-marker]:bg-primary/15 [&_.citation-marker]:px-1 [&_.citation-marker]:text-primary"
        onClick={onClick}
        dangerouslySetInnerHTML={{ __html: html }}
      />
      {message.error && <p className="text-destructive text-xs">{message.error}</p>}
      {!streaming && message.tokensOut !== null && (
        <p className="text-xs text-muted-foreground">
          {message.model} · {message.tokensIn ?? 0} in / {message.tokensOut} out
          {message.durationMs !== null ? ` · ${formatDuration(message.durationMs)}` : ''}
        </p>
      )}
      {citations.length > 0 && (
        <p className="text-xs text-muted-foreground">
          {citations.filter((c) => c.validated).length}/{citations.length} validated citations
        </p>
      )}
    </AssistantMessage>
  )
}
