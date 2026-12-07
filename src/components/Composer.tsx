import { useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { ArrowUpIcon, FileTextIcon, PlusIcon, RefreshCwIcon, Settings2Icon, SquareIcon, XIcon } from 'lucide-react'
import { useStore } from '@/stores/reactive'
import { settings, saveSettingsNow } from '@/stores/settings'
import { chats, isStopping, sendQuestion, stopStreaming } from '@/stores/chats'
import { getActiveProject, projects, type FileEntry } from '@/stores/projects'
import { pushToast } from '@/stores/toasts'
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem,
  DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem,
  DropdownMenuSeparator, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupTextarea } from '@/components/ui/input-group'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ScrollArea } from '@/components/ui/scroll-area'
import { RightPanel } from '@/components/RightPanel'

interface Attachment { path: string; name: string }

export function Composer({ projectId, suggestions: _suggestions = [] }: {
  projectId?: number | null
  suggestions?: string[]
}) {
  useStore(chats)
  useStore(settings)
  useStore(projects)
  const [text, setText] = useState('')
  const [attachments, setAttachments] = useState<Attachment[]>([])
  const [models, setModels] = useState<string[]>([])
  const [pickerOpen, setPickerOpen] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const box = useRef<HTMLTextAreaElement>(null)

  const streamingId = chats.streamingIds[0] ?? null
  const streaming = streamingId !== null
  const stopping = streamingId !== null && isStopping(streamingId)
  const currentModel = settings.value.provider.model || 'No model'
  const mentionProjectId = projectId ?? getActiveProject()?.id ?? null
  const mentionFiles: FileEntry[] = mentionProjectId === null ? [] : projects.files[mentionProjectId] ?? []

  useEffect(() => {
    const element = box.current
    if (!element) return
    element.style.height = 'auto'
    element.style.height = `${Math.min(element.scrollHeight, 160)}px`
  }, [text])

  async function loadModels() {
    try {
      const result = await invoke<{ models: string[] }>('provider_models')
      setModels(result.models)
    } catch {
      setModels([])
    }
  }

  function chooseModel(model: string) {
    setPickerOpen(false)
    settings.value.provider.model = model
    void saveSettingsNow()
  }

  // Opening settings from the picker closes the menu first: the Dialog is
  // portalled outside it, so no outside-click handler can close it on open.
  function openModelSettings(model: string) {
    if (model.trim()) {
      settings.value.provider.model = model
      void saveSettingsNow()
    }
    setPickerOpen(false)
    setSettingsOpen(true)
  }

  function submit() {
    if (streaming || (!text.trim() && !attachments.length)) return
    void sendQuestion(text, attachments.map((file) => file.path), projectId)
    setText('')
    setAttachments([])
  }

  function onKeyDown(event: React.KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault()
      submit()
    }
  }

  async function attachFile() {
    const path = await open({
      multiple: false,
      title: 'Attach a file',
      filters: [{ name: 'Text, Markdown, code and PDF', extensions: ['txt', 'md', 'markdown', 'pdf', 'json', 'toml', 'yaml', 'yml', 'rs', 'ts', 'tsx', 'js', 'jsx', 'py', 'go', 'c', 'cpp', 'h', 'java', 'css', 'html', 'xml', 'sql', 'sh', 'svg'] }],
    })
    if (typeof path !== 'string') return
    try {
      const file = await invoke<{ path: string; truncated: boolean }>('file_attach', { path })
      setAttachments((current) => [...current, { path: file.path, name: file.path.split('/').at(-1) ?? file.path }])
      box.current?.focus()
    } catch (error) {
      pushToast(String(error), 'error', 'app', { title: 'Cannot attach the file' })
    }
  }

  async function attachMentioned(file: FileEntry) {
    if (mentionProjectId === null) return
    try {
      const result = await invoke<{ path: string }>('file_attach_project', {
        projectId: mentionProjectId,
        relPath: file.relPath,
      })
      const name = file.relPath.split('/').at(-1) ?? file.relPath
      setAttachments((current) => [...current, { path: result.path, name }])
      // Replace the half-typed @token, as the old composer did; don't append a
      // second mention after it.
      const caret = box.current?.selectionStart ?? text.length
      const match = /@([^\s@]*)$/.exec(text.slice(0, caret))
      const insert = `@${name} `
      const start = match ? caret - match[0].length : caret
      setText((current) => current.slice(0, start) + insert + current.slice(caret))
      requestAnimationFrame(() => {
        box.current?.focus()
        box.current?.setSelectionRange(start + insert.length, start + insert.length)
      })
    } catch (error) {
      pushToast(String(error), 'error', 'app', { title: 'Cannot attach the file' })
    }
  }

  function mention() {
    const caret = box.current?.selectionStart ?? text.length
    const match = /@([^\s@]*)$/.exec(text.slice(0, caret))
    if (!match || mentionProjectId === null) return null
    return mentionFiles.filter((file) => file.relPath.toLowerCase().includes(match[1].toLowerCase())).slice(0, 8)
  }

  const matches = mention()

  return (
    <footer className="bg-background px-6 py-3">
      <div className="mx-auto w-full max-w-3xl space-y-2">
        {attachments.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {attachments.map((file, index) => (
              <span key={file.path} className="inline-flex items-center gap-1 rounded-md border bg-muted px-2 py-1 text-xs" title={file.path}>
                <FileTextIcon className="size-3" /> {file.name}
                <button type="button" aria-label={`Remove ${file.name}`} onClick={() => setAttachments((files) => files.filter((_, i) => i !== index))}>
                  <XIcon className="size-3" />
                </button>
              </span>
            ))}
          </div>
        )}
        {matches && matches.length > 0 && (
          <div className="rounded-md border bg-popover p-1" role="listbox" aria-label="Files in this project">
            {matches.map((file) => (
              <button key={file.relPath} type="button" role="option" className="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-xs hover:bg-accent" onClick={() => void attachMentioned(file)}>
                <FileTextIcon className="size-3" /> {file.relPath}
              </button>
            ))}
          </div>
        )}
        <InputGroup>
          <InputGroupTextarea
            ref={box}
            value={text}
            rows={2}
            aria-label="Message"
            placeholder="How can I help you today?"
            onChange={(event) => setText(event.target.value)}
            onKeyDown={onKeyDown}
          />
          <InputGroupAddon align="block-end">
            <Tooltip>
              <TooltipTrigger render={
                <InputGroupButton type="button" size="icon-sm" variant="outline" aria-label="Attach a file" onClick={() => void attachFile()}>
                  <PlusIcon />
                </InputGroupButton>
              } />
              <TooltipContent>Attach a file</TooltipContent>
            </Tooltip>
            {/* AI Elements Model Selector: DropdownMenu, no search field. */}
            <DropdownMenu open={pickerOpen} onOpenChange={(next) => { setPickerOpen(next); if (next) void loadModels() }}>
              <DropdownMenuTrigger render={
                <InputGroupButton size="sm" variant="outline" aria-label={`Model: ${currentModel}`}>
                  <span className="max-w-40 truncate">{currentModel}</span>
                </InputGroupButton>
              } />
              <DropdownMenuContent align="start" className="w-72">
                <DropdownMenuGroup>
                  <DropdownMenuLabel>Available models</DropdownMenuLabel>
                </DropdownMenuGroup>
                <DropdownMenuRadioGroup value={currentModel} onValueChange={chooseModel}>
                  {models.length ? models.map((model) => (
                    <div key={model} className="group flex items-center">
                      <DropdownMenuRadioItem value={model} className="min-w-0 flex-1">
                        <span className="truncate">{model}</span>
                      </DropdownMenuRadioItem>
                      <Tooltip>
                        <TooltipTrigger render={
                          <button
                            type="button"
                            aria-label={`Settings for ${model}`}
                            className="mr-1 rounded p-1 text-muted-foreground opacity-0 transition-opacity hover:bg-accent hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100"
                            onPointerDown={(event: React.PointerEvent) => event.stopPropagation()}
                            onClick={(event: React.MouseEvent) => { event.stopPropagation(); openModelSettings(model) }}
                          >
                            <Settings2Icon className="size-4" />
                          </button>
                        } />
                        <TooltipContent>Model settings</TooltipContent>
                      </Tooltip>
                    </div>
                  )) : <p className="px-2 py-1 text-xs text-muted-foreground">The provider returned no models.</p>}
                </DropdownMenuRadioGroup>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => void loadModels()}>
                  <RefreshCwIcon className="size-4" /> Refresh models
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
            <Tooltip>
              <TooltipTrigger render={
                <InputGroupButton size="icon-sm" variant="ghost" aria-label="Model settings"
                  className="opacity-60 hover:opacity-100" onClick={() => openModelSettings(currentModel)}>
                  <Settings2Icon />
                </InputGroupButton>
              } />
              <TooltipContent>Model settings</TooltipContent>
            </Tooltip>
            {streaming ? (
              <InputGroupButton type="button" size="icon-sm" variant="destructive" className="ml-auto rounded-full"
                aria-label="Stop" disabled={stopping} onClick={() => streamingId && void stopStreaming(streamingId)}>
                <SquareIcon />
              </InputGroupButton>
            ) : (
              <InputGroupButton type="submit" size="icon-sm" className="ml-auto rounded-full" aria-label="Send"
                disabled={!text.trim() && attachments.length === 0} onClick={submit}>
                <ArrowUpIcon />
              </InputGroupButton>
            )}
          </InputGroupAddon>
        </InputGroup>
      </div>
      <Dialog open={settingsOpen} onOpenChange={setSettingsOpen}>
        <DialogContent className="max-h-[80vh] w-[min(680px,95vw)] overflow-hidden p-0">
          <DialogHeader className="border-b p-4"><DialogTitle>Model settings</DialogTitle></DialogHeader>
          <ScrollArea className="max-h-[65vh]"><RightPanel /></ScrollArea>
        </DialogContent>
      </Dialog>
    </footer>
  )
}
