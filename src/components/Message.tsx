import { useEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { CheckIcon, CopyIcon, PencilIcon, RotateCcwIcon, Trash2Icon, XIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { Textarea } from '@/components/ui/textarea'
import { Bubble, BubbleContent } from '@/components/ui/bubble'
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
  onEdit,
  onCitation,
}: {
  message: ChatMessage
  streaming?: boolean
  phase?: 'thinking' | 'searching' | 'processing' | 'writing' | null
  onRegenerate?: () => void
  onDelete?: () => void
  onEdit?: (text: string) => void
  onCitation?: (chunkId: number) => void
}) {
  const [copied, setCopied] = useState(false)
  const [copiedCode, setCopiedCode] = useState<number | null>(null)
  const [codeSlots, setCodeSlots] = useState<HTMLElement[]>([])
  const [editing, setEditing] = useState(false)
  const [draft, setDraft] = useState(message.content)
  const body = useRef<HTMLDivElement>(null)
  const editBox = useRef<HTMLTextAreaElement>(null)
  const html = useMemo(
    () => renderMarkdown(message.content || (streaming ? '…' : '')),
    [message.content, streaming],
  )

  useEffect(() => {
    if (!body.current || message.role !== 'assistant') return
    highlightCode(body.current)
    setCodeSlots([...body.current.querySelectorAll<HTMLElement>('[data-code-copy]')])
  }, [message.content, message.role])

  useEffect(() => {
    if (!editing) return
    editBox.current?.focus()
    editBox.current?.setSelectionRange(message.content.length, message.content.length)
  }, [editing, message.content.length])

  function saveEdit() {
    const text = draft.trim()
    if (!text) return
    setEditing(false)
    onEdit?.(text)
  }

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

  async function copyCode(index: number) {
    const code = codeSlots[index]?.parentElement?.querySelector('code')?.textContent ?? ''
    try {
      await navigator.clipboard.writeText(code)
      setCopiedCode(index)
      pushToast('Copied to clipboard.', 'success', 'app')
      setTimeout(() => setCopiedCode((current) => (current === index ? null : current)), 2000)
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
        editing ? (
          <>
            <Action label="Cancel edit" onClick={() => setEditing(false)}><XIcon /></Action>
            <Action label="Save edit" onClick={saveEdit}><CheckIcon /></Action>
          </>
        ) : (
          <>
            {onEdit && <Action label="Edit message" onClick={() => { setDraft(message.content); setEditing(true) }}><PencilIcon /></Action>}
            {onDelete && <Action label="Delete message" onClick={onDelete}><Trash2Icon /></Action>}
          </>
        )
      }>
        {editing ? (
          <Textarea
            ref={editBox}
            value={draft}
            aria-label="Edit message"
            className="w-80 max-w-full bg-transparent px-0 text-sm"
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault()
                setEditing(false)
              } else if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
                event.preventDefault()
                saveEdit()
              }
            }}
          />
        ) : message.content}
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
      <Bubble align="start" variant="outline" className="max-w-full">
        <BubbleContent className="w-full max-w-full rounded-xl p-3">
          <div
            ref={body}
            className="md-body"
            onClick={onClick}
            dangerouslySetInnerHTML={{ __html: html }}
          />
        </BubbleContent>
      </Bubble>
      {codeSlots.map((slot, index) => createPortal(
        <Action label={copiedCode === index ? 'Copied' : 'Copy code'} onClick={() => void copyCode(index)}>
          {copiedCode === index ? <CheckIcon /> : <CopyIcon />}
        </Action>,
        slot,
        `code-copy-${index}`,
      ))}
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
