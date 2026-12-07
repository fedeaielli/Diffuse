import { SearchIcon, SettingsIcon, SquarePenIcon, UserRoundIcon } from 'lucide-react'
import { useStore } from '@/stores/reactive'
import { ui, openSettings } from '@/stores/ui'
import { newGlobalChat } from '@/stores/chats'
import { settings } from '@/stores/settings'
import { Button } from '@/components/ui/button'
import { Kbd } from '@/components/ui/kbd'
import { Separator } from '@/components/ui/separator'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ChatsPanel } from '@/components/ChatsPanel'

export function Sidebar() {
  useStore(ui)
  useStore(settings)
  return (
    <aside className="flex h-full min-w-0 flex-col bg-muted/20">
      <div className="flex h-8 items-center border-b px-3 text-sm font-semibold">Diffuse</div>
      <nav className="flex flex-col gap-0.5 p-2" aria-label="Sidebar actions">
        <Tooltip>
          <TooltipTrigger render={
            <Button size="sm" variant="secondary" className="justify-start" onClick={() => void newGlobalChat()}>
              <SquarePenIcon /> New chat <Kbd className="ml-auto">Ctrl+N</Kbd>
            </Button>
          } />
          <TooltipContent>New chat <Kbd>Ctrl+N</Kbd></TooltipContent>
        </Tooltip>
        <Button size="sm" variant="ghost" className="justify-start" onClick={() => { ui.commandOpen = true }}>
          <SearchIcon /> Search <Kbd className="ml-auto">Ctrl+P</Kbd>
        </Button>
      </nav>
      <Separator />
      <ScrollArea className="min-h-0 flex-1"><ChatsPanel /></ScrollArea>
      <Separator />
      <div className="flex flex-col gap-0.5 p-2">
        <Button size="sm" variant="ghost" className="justify-start" onClick={() => openSettings('account')}>
          <UserRoundIcon /> <span className="truncate">{settings.value.profile.name}</span>
        </Button>
        <Button size="sm" variant="ghost" className="justify-start" onClick={() => openSettings('appearance')}>
          <SettingsIcon /> Settings <Kbd className="ml-auto">Ctrl+,</Kbd>
        </Button>
      </div>
    </aside>
  )
}
