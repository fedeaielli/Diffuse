import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card'

// AI Elements pattern: Inline Citation = a source marker hovering over its text.
export function InlineCitation({
  index,
  text,
  onClick,
}: {
  index: number
  text: string
  onClick?: () => void
}) {
  return (
    <HoverCard>
      <HoverCardTrigger render={
        <button
          type="button"
          onClick={onClick}
          className="mx-0.5 rounded bg-primary/15 px-1 text-xs font-medium text-primary hover:bg-primary/25"
          aria-label={`Source ${index}`}
        >
          [{index}]
        </button>
      } />
      <HoverCardContent className="max-w-md text-xs">
        <p className="line-clamp-6 whitespace-pre-wrap leading-relaxed">{text}</p>
      </HoverCardContent>
    </HoverCard>
  )
}
