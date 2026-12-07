import { useEffect, useState } from 'react'
import { useStore } from '@/stores/reactive'
import { settings, saveSettingsSoon } from '@/stores/settings'
import { indexState } from '@/stores/index'
import { projects, startIndex } from '@/stores/projects'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { Field, FieldLabel, FieldDescription } from '@/components/ui/field'
import { Switch } from '@/components/ui/switch'
import { Slider } from '@/components/ui/slider'
import { Progress } from '@/components/ui/progress'

export function IndexingSection() {
  useStore(settings)
  useStore(indexState)
  useStore(projects)
  const indexing = settings.value.indexing
  const [excludes, setExcludes] = useState(indexing.excludes.join('\n'))

  useEffect(() => { setExcludes(indexing.excludes.join('\n')) }, [indexing.excludes.length])

  return (
    <>
      <div className="space-y-5">
      <section className="space-y-3">
        <h3 className="text-sm font-medium">Watcher</h3>
        <label className="flex items-center gap-2 text-sm">
          <Switch checked={indexing.watch} onCheckedChange={(checked) => { indexing.watch = checked; saveSettingsSoon() }} />
          Watch project folders and reindex changed files
        </label>
        <Field>
          <FieldLabel>Debounce · {indexing.debounceMs} ms</FieldLabel>
          <Slider min={100} max={3000} step={100} value={[indexing.debounceMs] as number[]}
            onValueChange={(value) => { indexing.debounceMs = Number(Array.isArray(value) ? value[0] : value); saveSettingsSoon() }} className="w-full max-w-md" />
        </Field>
      </section>
      <section className="space-y-3 border-t pt-4">
        <h3 className="text-sm font-medium">Files and chunks</h3>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <Field><FieldLabel>Max text bytes</FieldLabel><Input type="number" value={indexing.maxTextBytes}
            onChange={(event) => { indexing.maxTextBytes = Number(event.target.value); saveSettingsSoon() }} /></Field>
          <Field><FieldLabel>Max PDF bytes</FieldLabel><Input type="number" value={indexing.maxPdfBytes}
            onChange={(event) => { indexing.maxPdfBytes = Number(event.target.value); saveSettingsSoon() }} /></Field>
          <Field><FieldLabel>Chunk tokens</FieldLabel><Input type="number" value={indexing.chunkTokens}
            onChange={(event) => { indexing.chunkTokens = Number(event.target.value); saveSettingsSoon() }} /></Field>
          <Field><FieldLabel>Overlap tokens</FieldLabel><Input type="number" value={indexing.overlapTokens}
            onChange={(event) => { indexing.overlapTokens = Number(event.target.value); saveSettingsSoon() }} /></Field>
        </div>
        <FieldDescription>Changing chunk size requires a full reindex.</FieldDescription>
      </section>
      </div>

      <div className="space-y-5">
      <section className="space-y-3">
        <h3 className="text-sm font-medium">Exclusions</h3>
        <Field><FieldLabel>Exclude globs (one per line)</FieldLabel>
          <Textarea className="min-h-20" value={excludes}
            onChange={(event) => {
              setExcludes(event.target.value)
              indexing.excludes = event.target.value.split('\n').map((line) => line.trim()).filter(Boolean)
              saveSettingsSoon()
            }} />
        </Field>
      </section>
      <section className="space-y-3 border-t pt-4">
        <h3 className="text-sm font-medium">Index actions</h3>
        {indexState.status === 'indexing' && <Progress value={indexState.total ? Math.round((indexState.done / indexState.total) * 100) : 0} />}
        <div className="flex flex-wrap gap-2">
          {projects.items.map((project) => <Button key={project.id} variant="outline" size="sm" onClick={() => void startIndex(project.id)}>Reindex {project.name}</Button>)}
        </div>
      </section>
      </div>
    </>
  )
}
