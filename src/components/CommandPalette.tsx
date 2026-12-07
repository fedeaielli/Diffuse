import { useStore } from '@/stores/reactive'
import { ui, openSettings, openFilePreview } from '@/stores/ui'
import { projects, addProject, startIndex, getActiveProject } from '@/stores/projects'
import { chats, globalChats, projectChats, newGlobalChat, selectChat } from '@/stores/chats'
import { Command, CommandDialog, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList, CommandSeparator } from '@/components/ui/command'

export function CommandPalette() {
  useStore(ui)
  useStore(projects)
  useStore(chats)
  const project = getActiveProject()

  function run(action: () => void | Promise<unknown>) {
    ui.commandOpen = false
    void action()
  }

  return (
    <CommandDialog open={ui.commandOpen} onOpenChange={(next) => { ui.commandOpen = next }}>
      <Command>
      <CommandInput placeholder="Search commands, projects, files and chats…" />
      <CommandList>
        <CommandEmpty>No results.</CommandEmpty>
        <CommandGroup heading="Commands">
          <CommandItem onSelect={() => run(() => newGlobalChat())}>New global chat</CommandItem>
          <CommandItem onSelect={() => run(() => addProject())}>Add project…</CommandItem>
          {project && <CommandItem onSelect={() => run(() => startIndex(project.id))}>Reindex {project.name}</CommandItem>}
          <CommandItem onSelect={() => { ui.projectPageId = null; ui.filesOpen = false; ui.sidebarOpen = true; ui.revealProjects = true; ui.commandOpen = false }}>Show projects</CommandItem>
          {(['appearance', 'models', 'indexing', 'logs', 'account', 'about'] as const).map((tab) => (
            <CommandItem key={tab} onSelect={() => run(() => openSettings(tab))}>Settings: {tab}</CommandItem>
          ))}
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Projects">
          {projects.items.map((item) => (
            <CommandItem key={item.id} value={item.name} onSelect={() => { ui.projectPageId = item.id; ui.sidebarOpen = true; ui.commandOpen = false }}>{item.name}</CommandItem>
          ))}
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Files">
          {projects.items.flatMap((item) => (projects.files[item.id] ?? []).slice(0, 8).map((file) => (
            <CommandItem key={`${item.id}:${file.relPath}`} value={`${item.name}/${file.relPath}`}
              onSelect={() => run(() => openFilePreview(item.id, file.relPath))}>{item.name}/{file.relPath}</CommandItem>
          )))}
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Chats">
          {[...globalChats(), ...projects.items.flatMap((item) => projectChats(item.id))].slice(0, 8).map((chat) => (
            <CommandItem key={chat.id} value={chat.title} onSelect={() => run(() => selectChat(chat.id))}>{chat.title}</CommandItem>
          ))}
        </CommandGroup>
      </CommandList>
      </Command>
    </CommandDialog>
  )
}
