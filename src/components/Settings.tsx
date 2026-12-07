import type { ReactNode } from 'react'
import { useStore } from '@/stores/reactive'
import { ui, type SettingsTab } from '@/stores/ui'
import { applyAccent, applyTheme, THEMES } from '@/lib/utils/themes'
import { settings } from '@/stores/settings'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Slider } from '@/components/ui/slider'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Field, FieldLabel } from '@/components/ui/field'
import { ScrollArea, ScrollBar } from '@/components/ui/scroll-area'
import { ModelsSection } from '@/components/ModelsSection'
import { IndexingSection } from '@/components/IndexingSection'
import { LogsSection } from '@/components/LogsSection'
import { AccountSection } from '@/components/AccountSection'
import { AboutSection } from '@/components/AboutSection'

function Appearance() {
  useStore(ui)
  useStore(settings)
  const appearance = settings.value.appearance
  return (
    <>
      <div className="space-y-5">
        <Field>
          <FieldLabel>Theme</FieldLabel>
          <Select value={appearance.theme} onValueChange={(value) => { if (!value) return; appearance.theme = value; applyTheme(value); applyAccent(appearance.accent) }}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>{THEMES.map((theme) => <SelectItem key={theme.id} value={theme.id}>{theme.label}</SelectItem>)}</SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>UI font size · {appearance.uiFontSize}px</FieldLabel>
          <Slider min={12} max={20} step={1} value={[appearance.uiFontSize] as number[]}
            onValueChange={(value) => { const size = Number(Array.isArray(value) ? value[0] : value); appearance.uiFontSize = size; document.documentElement.style.fontSize = `${size}px` }}
            className="w-full" />
        </Field>
      </div>
      <div className="space-y-5">
        <Field>
          <FieldLabel>Accent</FieldLabel>
          <div className="flex flex-wrap gap-2">
            {['#0078d4', '#0f766e', '#7c3aed', '#c2410c', '#2563eb'].map((color) => (
              <button key={color} type="button" aria-label={`Accent ${color}`}
                className="size-7 rounded-full border-2 border-background ring-1 ring-border"
                style={{ background: color, outline: appearance.accent === color ? `2px solid ${color}` : undefined }}
                onClick={() => { appearance.accent = color; applyAccent(color) }} />
            ))}
          </div>
        </Field>
        <div className="rounded-lg border bg-muted/30 p-4">
          <p className="text-xs text-muted-foreground">Preview</p>
          <p className="mt-2 font-medium" style={{ color: appearance.accent, fontSize: `${appearance.uiFontSize}px` }}>
            The answer is in the sources [1].
          </p>
        </div>
      </div>
    </>
  )
}

const TABS: { id: SettingsTab; label: string; title: string; description?: string }[] = [
  { id: 'appearance', label: 'Appearance', title: 'Appearance', description: 'Theme, accent and text size.' },
  { id: 'models', label: 'Models', title: 'Models', description: 'Provider, model and the local embedding weights.' },
  { id: 'indexing', label: 'Indexing', title: 'Indexing', description: 'What gets indexed and when.' },
  { id: 'logs', label: 'Logs', title: 'Logs', description: 'Session and rotated logs. Keys are never logged.' },
  { id: 'account', label: 'Account', title: 'Account', description: 'Local profile and data.' },
  { id: 'about', label: 'About', title: 'About', description: 'Version and credits.' },
]

const CONTENT: Record<SettingsTab, ReactNode> = {
  appearance: <Appearance />,
  models: <ModelsSection />,
  indexing: <IndexingSection />,
  logs: <LogsSection />,
  account: <AccountSection />,
  about: <AboutSection />,
}

export function Settings() {
  useStore(ui)
  useStore(settings)
  const active = TABS.find((tab) => tab.id === ui.settingsTab) ?? TABS[0]
  const triggers = TABS.map((tab) => (
    <TabsTrigger key={tab.id} value={tab.id}
      className="shrink-0 justify-start py-3 data-active:bg-primary/10! data-active:text-primary! data-active:font-medium">
      {tab.label}
    </TabsTrigger>
  ))
  return (
    <Dialog open={ui.settingsOpen} onOpenChange={(next) => { ui.settingsOpen = next }}>
      <DialogContent className="flex h-[640px] max-h-[85vh] w-[min(920px,95vw)] max-w-none sm:max-w-none! flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 gap-1 border-b p-4">
          <DialogTitle>Settings</DialogTitle>
          <DialogDescription>Local preferences. Provider keys stay in the OS keyring.</DialogDescription>
        </DialogHeader>
        <Tabs
          orientation={ui.narrow ? 'horizontal' : 'vertical'}
          value={ui.settingsTab}
          onValueChange={(value) => { ui.settingsTab = value as SettingsTab }}
          className={ui.narrow ? 'flex min-h-0 flex-1 flex-col gap-0' : 'flex min-h-0 flex-1 flex-row gap-0'}
        >
          {ui.narrow ? (
            <ScrollArea className="w-full! shrink-0">
              <TabsList variant="line" className="flex h-auto w-max min-w-full flex-row items-center justify-start rounded-none border-b p-2">
                {triggers}
              </TabsList>
              <ScrollBar orientation="horizontal" />
            </ScrollArea>
          ) : (
            <TabsList variant="line" className="flex h-auto w-48! shrink-0 flex-col justify-start gap-3 rounded-none border-r px-2 py-4">
              {triggers}
            </TabsList>
          )}
          <ScrollArea className="min-h-0 min-w-0 flex-1">
            <div className="p-4">
              <TabsContent value={active.id} className="w-full">
                <Card className="flex h-full w-full flex-col overflow-hidden">
                  <CardHeader className="shrink-0 border-b">
                    <CardTitle>{active.title}</CardTitle>
                    {active.description && <CardDescription>{active.description}</CardDescription>}
                  </CardHeader>
                  <CardContent className="p-6">
                    <div className={ui.narrow ? 'grid grid-cols-1 gap-6' : 'grid grid-cols-2 items-start gap-x-8 gap-y-6'}>
                      {CONTENT[active.id]}
                    </div>
                  </CardContent>
                </Card>
              </TabsContent>
            </div>
          </ScrollArea>
        </Tabs>
      </DialogContent>
    </Dialog>
  )
}
