import { useEffect, useState } from 'react'
import { ChevronDownIcon, ChevronRightIcon, FolderIcon, MoreHorizontalIcon, PencilIcon, PlusIcon, RefreshCwIcon, SearchIcon, Trash2Icon } from 'lucide-react'
import { useStore } from '@/stores/reactive'
import { projects, addProject, removeProject, renameProject, startIndex, loadFiles } from '@/stores/projects'
import { chats, globalChats, projectChats, selectChat, createChat, newGlobalChat, renameChat, deleteChat, type Chat } from '@/stores/chats'
import { ui } from '@/stores/ui'
import { settings, saveSettingsSoon } from '@/stores/settings'
import { confirmDialog } from '@/stores/confirm'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ProjectTree } from '@/components/ProjectTree'

const BUCKETS = ['Today', 'Yesterday', 'Previous 7 days', 'Older']

function bucket(seconds: number) {
  const days = Math.floor((Date.now() / 1000 - seconds) / 86400)
  return days < 1 ? BUCKETS[0] : days < 2 ? BUCKETS[1] : days < 7 ? BUCKETS[2] : BUCKETS[3]
}

function ChatRow({ chat }: { chat: Chat }) {
  const [renaming, setRenaming] = useState(false)
  const [title, setTitle] = useState(chat.title)
  const active = chats.activeId === chat.id

  function commit() {
    setRenaming(false)
    if (title.trim() && title !== chat.title) void renameChat(chat.id, title)
  }

  return (
    <div className="group flex items-center gap-1">
      {renaming ? (
        <Input autoFocus value={title} onChange={(event) => setTitle(event.target.value)}
          onBlur={commit} onKeyDown={(event) => { if (event.key === 'Enter') commit(); if (event.key === 'Escape') setRenaming(false) }}
          className="h-7 text-xs" aria-label="Chat title" />
      ) : (
        <Button variant={active ? 'secondary' : 'ghost'} size="sm"
          className="h-7 min-w-0 flex-1 justify-start text-xs font-normal"
          onDoubleClick={() => setRenaming(true)} onClick={() => void selectChat(chat.id)}>
          <span className="truncate">{chat.title}</span>
        </Button>
      )}
      {!renaming && (
        <DropdownMenu>
          <DropdownMenuTrigger render={
            <Button variant="ghost" size="icon-sm" className="size-7 opacity-0 group-hover:opacity-100 focus-visible:opacity-100" aria-label="Chat actions">
              <MoreHorizontalIcon />
            </Button>
          } />
          <DropdownMenuContent align="end">
            <DropdownMenuItem onClick={() => setRenaming(true)}><PencilIcon /> Rename</DropdownMenuItem>
            <DropdownMenuItem onClick={() => {
              void confirmDialog({ title: 'Delete chat?', message: `“${chat.title}” will be removed.`, kind: 'warning', confirmLabel: 'Delete' })
                .then((ok) => { if (ok) void deleteChat(chat.id) })
            }}><Trash2Icon /> Delete</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </div>
  )
}

export function ChatsPanel() {
  useStore(chats)
  useStore(projects)
  useStore(settings)
  useStore(ui)
  const [query, setQuery] = useState('')
  const [renaming, setRenaming] = useState<{ id: number; name: string } | null>(null)

  // Ctrl+3 / "Show projects" asks the folder to reveal itself.
  useEffect(() => {
    if (!ui.revealProjects) return
    settings.value.ui.projectsOpen = true
    ui.revealProjects = false
    saveSettingsSoon()
  }, [ui.revealProjects])

  async function remove(id: number) {
    const ok = await confirmDialog({ title: 'Remove project?', message: 'The folder on disk is not touched.', kind: 'warning', confirmLabel: 'Remove' })
    if (ok) await removeProject(id)
  }

  return (
    <div className="space-y-2 p-2">
      <div className="flex gap-1">
        <Button size="sm" className="flex-1 justify-start" onClick={() => void newGlobalChat()}><PlusIcon /> New chat</Button>
        <Tooltip>
          <TooltipTrigger render={
            <Button variant="outline" size="icon-sm" aria-label="Add project" onClick={() => void addProject()}><FolderIcon /></Button>
          } />
          <TooltipContent>Add project</TooltipContent>
        </Tooltip>
      </div>
      <label className="relative block">
        <SearchIcon className="absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
        <Input value={query} onChange={(event) => setQuery(event.target.value)} aria-label="Search chats" placeholder="Search chats" className="h-8 pl-7 text-xs" />
      </label>

      <section>
        <Button variant="ghost" size="sm" className="w-full justify-start text-xs font-medium"
          onClick={() => { settings.value.ui.projectsOpen = !settings.value.ui.projectsOpen; saveSettingsSoon() }}>
          {settings.value.ui.projectsOpen ? <ChevronDownIcon className="size-4" /> : <ChevronRightIcon className="size-4" />}
          Projects <span className="ml-auto text-muted-foreground">{projects.items.length}</span>
        </Button>
        {settings.value.ui.projectsOpen && (
          <div className="pl-2">
            {projects.items.map((project) => {
              const open = settings.value.ui.expandedProjects.includes(project.id)
              return (
                <div key={project.id} className="group">
                  <div className="flex items-center gap-1">
                    <Button variant="ghost" size="sm" className="h-7 min-w-0 flex-1 justify-start text-xs font-normal"
                      onClick={() => {
                        ui.projectPageId = project.id
                        settings.value.ui.expandedProjects = open ? settings.value.ui.expandedProjects.filter((id: number) => id !== project.id) : [...settings.value.ui.expandedProjects, project.id]
                        saveSettingsSoon()
                        if (!projects.files[project.id]) void loadFiles(project.id)
                      }}>
                      {open ? <ChevronDownIcon className="size-3.5" /> : <ChevronRightIcon className="size-3.5" />}
                      <span className="truncate">{project.name}</span>
                    </Button>
                    <DropdownMenu>
                      <DropdownMenuTrigger render={
                        <Button variant="ghost" size="icon-sm" className="size-7 opacity-0 group-hover:opacity-100 focus-visible:opacity-100" aria-label="Project actions"><MoreHorizontalIcon /></Button>
                      } />
                      <DropdownMenuContent align="end">
                        <DropdownMenuItem onClick={() => void createChat(project.id)}><PlusIcon /> New chat</DropdownMenuItem>
                        <DropdownMenuItem onClick={() => setRenaming({ id: project.id, name: project.name })}><PencilIcon /> Rename</DropdownMenuItem>
                        <DropdownMenuItem onClick={() => void startIndex(project.id)}><RefreshCwIcon /> Reindex</DropdownMenuItem>
                        <DropdownMenuItem onClick={() => void remove(project.id)}><Trash2Icon /> Remove</DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </div>
                  {open && (
                    <div className="pl-4">
                      {projectChats(project.id).filter((chat) => chat.title.toLowerCase().includes(query.toLowerCase())).map((chat) => <ChatRow key={chat.id} chat={chat} />)}
                      {projects.files[project.id] && <ProjectTree files={projects.files[project.id]} projectId={project.id} />}
                    </div>
                  )}
                </div>
              )
            })}
          </div>
        )}
      </section>

      <section>
        <h2 className="px-2 py-1 text-xs font-medium text-muted-foreground">Chats</h2>
        {BUCKETS.map((label) => {
          const visible = globalChats().filter((chat) => chat.title.toLowerCase().includes(query.toLowerCase()) && bucket(chat.updatedAt) === label)
          return visible.length ? (
            <div key={label}>
              <p className="px-2 py-1 text-xs text-muted-foreground">{label}</p>
              {visible.map((chat) => <ChatRow key={chat.id} chat={chat} />)}
            </div>
          ) : null
        })}
      </section>
      <Dialog open={renaming !== null} onOpenChange={(next) => { if (!next) setRenaming(null) }}>
        <DialogContent>
          <DialogHeader><DialogTitle>Rename project</DialogTitle></DialogHeader>
          <Input value={renaming?.name ?? ''} aria-label="Project name"
            onChange={(event) => setRenaming((current) => current && { ...current, name: event.target.value })} />
          <DialogFooter>
            <Button variant="outline" onClick={() => setRenaming(null)}>Cancel</Button>
            <Button onClick={() => { if (renaming) void renameProject(renaming.id, renaming.name); setRenaming(null) }}>Save</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
