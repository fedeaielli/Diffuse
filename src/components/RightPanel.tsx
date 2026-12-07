import { useStore } from '@/stores/reactive'
import { settings, saveSettingsSoon } from '@/stores/settings'
import { indexState } from '@/stores/index'
import { getActiveProject, projects, startIndex, stopIndex } from '@/stores/projects'
import { chats, chatTopK, getActiveChat, setChatTopK, type Source } from '@/stores/chats'
import { openSettings, openPreview } from '@/stores/ui'
import { budgetOf } from '@/lib/utils/config'
import { ContextMeter } from '@/components/ai/context'
import { Sources } from '@/components/ai/sources'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Field, FieldLabel } from '@/components/ui/field'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { Progress } from '@/components/ui/progress'
import { Separator } from '@/components/ui/separator'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Badge } from '@/components/ui/badge'

const PROFILES = ['compact', 'standard', 'roomy', 'custom']

export function RightPanel() {
  useStore(settings)
  useStore(indexState)
  useStore(projects)
  useStore(chats)
  const provider = settings.value.provider
  const profile = settings.value.retrieval
  const budget = budgetOf(profile)
  const project = getActiveProject()
  const activeChat = getActiveChat()
  const override = chatTopK(activeChat)
  const lastAnswer = [...chats.messages].reverse().find((message) => message.role === 'assistant')
  const used = (lastAnswer?.tokensIn ?? 0) + (lastAnswer?.tokensOut ?? 0)
  const tune = settings.value.modelSettings[provider.model] ?? {
    temperature: provider.temperature,
    topP: provider.topP,
  }

  function setTune(patch: Partial<{ temperature: number; topP: number }>) {
    const model = provider.model.trim()
    if (!model) return
    settings.value.modelSettings[model] = {
      temperature: patch.temperature ?? tune.temperature,
      topP: patch.topP ?? tune.topP,
    }
    saveSettingsSoon()
  }

  function preview(source: Source) {
    openPreview({
      index: source.index,
      chunkId: source.chunkId,
      projectId: source.projectId,
      project: source.project,
      path: source.path,
      locator: source.locator,
      text: source.text,
      validated: chats.citations.some((citation) => citation.chunkId === source.chunkId),
    })
  }

  return (
    <ScrollArea className="h-full">
      <div className="flex flex-col gap-4 p-4 text-sm">
      <section className="space-y-2">
        <h2 className="text-xs font-medium text-muted-foreground">Sources</h2>
        <Sources items={chats.sources} onSelect={preview} />
      </section>
      <Separator />
      <section className="space-y-2">
        <h2 className="text-xs font-medium text-muted-foreground">Context</h2>
        <ContextMeter used={used} total={budget.contextWindow} />
        <Field>
          <FieldLabel>Sources for this chat</FieldLabel>
          <Select
            value={override === null ? '' : String(override)}
            onValueChange={(next) => { if (next !== null) void setChatTopK(next === '' ? null : Number(next)) }}
          >
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="">Follow profile ({budget.topK})</SelectItem>
              {[1, 2, 3, 4, 5, 6, 8, 10, 12].map((count) => (
                <SelectItem key={count} value={String(count)}>{count}</SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        {override !== null && (
          <Button variant="outline" size="sm" onClick={() => void setChatTopK(null)}>Use profile default</Button>
        )}
      </section>
      <Separator />
      <section className="space-y-3">
        <h2 className="text-xs font-medium text-muted-foreground">Provider · {provider.model || 'no model'}</h2>
        <Field>
          <FieldLabel>Model</FieldLabel>
          <Input value={provider.model} spellCheck={false} placeholder="model id"
            onChange={(event) => { provider.model = event.target.value; saveSettingsSoon() }} />
        </Field>
        <Field>
          <FieldLabel>Temperature</FieldLabel>
          <Slider min={0} max={2} step={0.1} value={[tune.temperature] as number[]}
            onValueChange={(value) => setTune({ temperature: Number(Array.isArray(value) ? value[0] : value) })} />
          <span className="text-xs text-muted-foreground">{tune.temperature}</span>
        </Field>
        <Field>
          <FieldLabel>Top P</FieldLabel>
          <Slider min={0} max={1} step={0.05} value={[tune.topP] as number[]}
            onValueChange={(value) => setTune({ topP: Number(Array.isArray(value) ? value[0] : value) })} />
          <span className="text-xs text-muted-foreground">{tune.topP}</span>
        </Field>
        <Field>
          <FieldLabel>Query budget</FieldLabel>
          <Select value={profile.profile}
            onValueChange={(next) => { if (next) { profile.profile = next; saveSettingsSoon() } }}>
            <SelectTrigger className="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>{PROFILES.map((id) => <SelectItem key={id} value={id}>{id}</SelectItem>)}</SelectContent>
          </Select>
        </Field>
        {profile.profile === 'custom' && (
          <Field>
            <FieldLabel>Context window</FieldLabel>
            <Input type="number" min={1024} max={32768} step={1024} value={profile.contextWindow}
              onChange={(event) => { profile.contextWindow = Math.min(32768, Math.max(1024, Number(event.target.value) || 1024)); saveSettingsSoon() }} />
          </Field>
        )}
        <p className="text-xs text-muted-foreground">Base URL: {provider.baseUrl || 'Not set'} · Mode: {profile.mode}</p>
      </section>
      <Separator />
      <section className="space-y-2">
        <h2 className="text-xs font-medium text-muted-foreground">Index</h2>
        <div className="flex flex-wrap gap-2 text-xs">
          <Badge variant="outline">{project?.name ?? 'No project'}</Badge>
          <Badge variant="outline">{indexState.status}</Badge>
          <Badge variant="outline">{indexState.modelReady ? 'Embeddings ready' : 'Keyword fallback'}</Badge>
        </div>
        {indexState.status === 'indexing' && (
          <Progress value={indexState.total ? Math.round((indexState.done / indexState.total) * 100) : 0} />
        )}
        <Button variant="outline" size="sm" disabled={!project || indexState.status === 'indexing'}
          onClick={() => project && void startIndex(project.id)}>Reindex project</Button>
        {indexState.status === 'indexing' && (
          <Button variant="outline" size="sm" onClick={() => void stopIndex()}>Stop indexing</Button>
        )}
      </section>
        <Button variant="ghost" size="sm" onClick={() => openSettings('models')}>Open settings</Button>
      </div>
    </ScrollArea>
  )
}
