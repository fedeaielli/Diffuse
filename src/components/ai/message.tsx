import type { ReactNode } from 'react'
import { Bubble, BubbleContent } from '@/components/ui/bubble'
import { Message, MessageContent, MessageFooter } from '@/components/ui/message'

// AI Elements pattern: Message. User turns are bubbles, replies are markdown.
export function UserMessage({ children, footer }: { children: ReactNode; footer?: ReactNode }) {
  return (
    <Message align="end">
      <MessageContent className="gap-2">
        <Bubble align="end" variant="muted"><BubbleContent>{children}</BubbleContent></Bubble>
        {footer && <MessageFooter>{footer}</MessageFooter>}
      </MessageContent>
    </Message>
  )
}

export function AssistantMessage({ children, footer }: { children: ReactNode; footer?: ReactNode }) {
  return (
    <Message>
      <MessageContent className="gap-2 min-w-0">
        {children}
        {footer && <MessageFooter className="px-0">{footer}</MessageFooter>}
      </MessageContent>
    </Message>
  )
}

export function MessageActions({ children }: { children: ReactNode }) {
  return <MessageFooter>{children}</MessageFooter>
}
