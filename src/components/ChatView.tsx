import { useEffect } from 'react'
import { useStore } from '@/stores/reactive'
import { chats, getActiveChat, deleteMessage, regenerate, citationsOf, editLastQuestion, sendQuestion } from '@/stores/chats'
import { getActiveProject, projectById, projects, loadFiles } from '@/stores/projects'
import { openPreview, toggleSidebar, ui } from '@/stores/ui'
import { suggestionsFor } from '@/lib/utils/suggestions'
import { Chat } from '@/components/ai/chat'
import { Suggestion } from '@/components/ai/suggestion'
import { MessageScrollerItem } from '@/components/ui/message-scroller'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Kbd } from '@/components/ui/kbd'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { PanelLeftIcon, PanelRightIcon } from 'lucide-react'
import { Message } from '@/components/Message'
import { Composer } from '@/components/Composer'

export function ChatView() {
  useStore(chats)
  useStore(projects)
  useStore(ui)
  const activeChat = getActiveChat()
  const activeProject = getActiveProject()
  const isGlobal = !activeChat || activeChat.projectId === null
  const scopeProject = activeChat?.projectId
    ? projectById(activeChat.projectId)
    : activeChat === null ? activeProject : null
  const suggestions = suggestionsFor(scopeProject ? projects.files[scopeProject.id] ?? [] : [])
  const indexedFiles = (scopeProject ? [scopeProject] : projects.items).reduce(
    (total, project) => total + (projects.files[project.id] ?? []).filter((file) => file.status === 'indexed').length,
    0,
  )
  const lastQuestionId = [...chats.messages].reverse().find((message) => message.role === 'user')?.id

  useEffect(() => {
    for (const project of scopeProject ? [scopeProject] : projects.items) {
      if (!projects.files[project.id]) void loadFiles(project.id)
    }
  }, [scopeProject?.id, projects.items.length])

  return (
    <section className="flex h-full min-w-0 flex-col bg-background">
      <header className="grid h-8 shrink-0 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-2 border-b px-3">
        <Tooltip>
          <TooltipTrigger render={
            <Button variant="ghost" size="icon-sm"
              aria-label={ui.sidebarOpen ? 'Hide sidebar' : 'Show sidebar'} onClick={toggleSidebar}>
              <PanelLeftIcon />
            </Button>
          } />
          <TooltipContent>{ui.sidebarOpen ? 'Hide sidebar' : 'Show sidebar'} <Kbd>Ctrl+B</Kbd></TooltipContent>
        </Tooltip>
        <div className="flex min-w-0 items-center justify-center gap-2">
          <h1 className="truncate text-sm font-medium">{activeChat?.title ?? 'New chat'}</h1>
          <Badge variant="secondary" className="shrink-0">
            {activeChat?.projectId ? activeProject?.name ?? 'Project' : 'Global'}
          </Badge>
        </div>
        <Tooltip>
          <TooltipTrigger render={
            <Button variant="ghost" size="icon-sm" className="justify-self-end"
              aria-label={ui.rightPanelOpen ? 'Hide details' : 'Show details'}
              onClick={() => { ui.rightPanelOpen = !ui.rightPanelOpen }}>
              <PanelRightIcon />
            </Button>
          } />
          <TooltipContent>
            {ui.rightPanelOpen ? 'Hide details' : 'Show details'} <Kbd>Ctrl+Shift+B</Kbd>
          </TooltipContent>
        </Tooltip>
      </header>
      <div className="min-h-0 flex-1">
        {chats.messages.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-3 px-6 text-center">
            <div className="flex gap-1.5" aria-hidden="true">
              {[8, 16, 26].map((size) => <span key={size} className="rounded-full border-2 border-primary" style={{ width: size, height: size }} />)}
            </div>
            <p className="text-lg font-medium">{isGlobal ? 'Ask anything' : 'Ask your files'}</p>
            {!isGlobal && <p className="text-xs text-muted-foreground">{indexedFiles} indexed files</p>}
            <p className="max-w-md text-sm text-muted-foreground">
              {isGlobal
                ? 'A global chat has no project knowledge. Attach a file to ask about it.'
                : 'Answers cite the file and line or PDF page they come from.'}
            </p>
            <div className="flex max-w-lg flex-wrap justify-center gap-2 pt-2">
              {suggestions.slice(0, 4).map((suggestion) => (
                <Suggestion key={suggestion} onClick={() => void sendQuestion(suggestion)}>
                  {suggestion}
                </Suggestion>
              ))}
            </div>
          </div>
        ) : (
          <Chat>
            {chats.messages.map((message) => (
              <MessageScrollerItem key={message.id} messageId={String(message.id)} scrollAnchor={message.role === 'user'}>
                <Message
                  message={message}
                  streaming={message.id === -1 && chats.streamingIds.length > 0}
                  phase={chats.phase}
                  onRegenerate={message.id === chats.messages.at(-1)?.id && message.role === 'assistant' ? () => void regenerate() : undefined}
                  onDelete={message.id > 0 ? () => void deleteMessage(message.id) : undefined}
                  onEdit={message.id === lastQuestionId && message.id > 0 && chats.streamingIds.length === 0
                    ? (text) => void editLastQuestion(message.id, text)
                    : undefined}
                  onCitation={(chunkId) => {
                    const citation = chats.citations.find((item) => item.chunkId === chunkId)
                      ?? [...chats.messages].reverse().flatMap((item) => citationsOf(item)).find((item) => item.chunkId === chunkId)
                    if (citation) openPreview(citation)
                  }}
                />
              </MessageScrollerItem>
            ))}
          </Chat>
        )}
      </div>
      <Composer projectId={activeChat?.projectId ?? null} suggestions={suggestions} />
    </section>
  )
}
