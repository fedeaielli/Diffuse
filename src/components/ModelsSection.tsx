import { useEffect, useState } from 'react'
import { Channel, invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { useStore } from '@/stores/reactive'
import { settings, saveSettingsSoon } from '@/stores/settings'
import { indexState } from '@/stores/index'
import { pushToast } from '@/stores/toasts'
import { PROVIDER_PRESETS } from '@/lib/utils/config'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Field, FieldLabel, FieldDescription } from '@/components/ui/field'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Progress } from '@/components/ui/progress'
import { Spinner } from '@/components/ui/spinner'

interface ModelStatus { ready: boolean; path: string; bytes: number; pinnedSha256: string }

export function ModelsSection() {
  useStore(settings)
  useStore(indexState)
  const provider = settings.value.provider
  const [key, setKey] = useState('')
  const [hasKey, setHasKey] = useState(false)
  const [models, setModels] = useState<string[]>([])
  const [latency, setLatency] = useState<number | null>(null)
  const [model, setModel] = useState<ModelStatus | null>(null)
  const [progress, setProgress] = useState<{ done: number; total: number | null } | null>(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    void (async () => {
      try {
        setHasKey(await invoke<boolean>('provider_key_status'))
        const status = await invoke<ModelStatus>('model_status')
        setModel(status)
        indexState.modelReady = status.ready
      } catch (error) {
        pushToast(`Could not read the backend state: ${String(error)}`, 'error', 'app')
      }
    })()
  }, [])

  function choosePreset(id: string | null) {
    if (!id) return
    const preset = PROVIDER_PRESETS.find((item) => item.id === id)
    if (!preset) return
    provider.preset = id
    provider.baseUrl = preset.baseUrl
    saveSettingsSoon()
  }

  async function saveKey() {
    if (!key.trim()) return
    try {
      await invoke('provider_key_set', { key })
      setHasKey(true)
      setKey('')
      pushToast('Key stored in the OS keyring.', 'success', 'app')
    } catch (error) { pushToast(String(error), 'error', 'app') }
  }

  async function fetchModels() {
    setBusy(true)
    try {
      const result = await invoke<{ models: string[]; ms: number }>('provider_models')
      setModels(result.models)
      setLatency(result.ms)
      if (result.models.length) { provider.model ||= result.models[0]; saveSettingsSoon() }
    } catch (error) { pushToast(String(error), 'error', 'app') }
    finally { setBusy(false) }
  }

  async function fetchModel(source: string | null) {
    setBusy(true)
    setProgress(null)
    const channel = new Channel<[number, number | null]>()
    channel.onmessage = ([done, total]) => setProgress({ done, total })
    try {
      setModel(await invoke<ModelStatus>('model_fetch', { source, progress: channel }))
      pushToast('Embedding model ready.', 'info', 'app')
    } catch (error) { pushToast(String(error), 'error', 'app') }
    finally { setBusy(false); setProgress(null) }
  }

  const percent = progress?.total ? Math.round((progress.done / progress.total) * 100) : null

  return (
    <>
      <div className="space-y-5">
      <section className="space-y-3">
        <h3 className="text-sm font-medium">Provider</h3>
        <div className="grid grid-cols-2 gap-3">
          <Field>
            <FieldLabel>Preset</FieldLabel>
            <Select value={provider.preset} onValueChange={choosePreset}>
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>{PROVIDER_PRESETS.map((preset) => <SelectItem key={preset.id} value={preset.id}>{preset.label}</SelectItem>)}</SelectContent>
            </Select>
          </Field>
          <Field>
            <FieldLabel>Base URL</FieldLabel>
            <Input value={provider.baseUrl} spellCheck={false} placeholder="https://…/v1"
              onChange={(event) => { provider.baseUrl = event.target.value; saveSettingsSoon() }} />
          </Field>
        </div>
        <label className="flex items-center gap-2 text-sm">
          <Switch checked={provider.allowPrivateHttp}
            onCheckedChange={(checked) => { provider.allowPrivateHttp = checked; saveSettingsSoon() }} />
          Allow plaintext HTTP on your local network
        </label>
        <div className="flex items-end gap-2">
          <Field className="flex-1">
            <FieldLabel>Model</FieldLabel>
            <Input value={provider.model} spellCheck={false} onChange={(event) => { provider.model = event.target.value; saveSettingsSoon() }} />
          </Field>
          <Button variant="outline" disabled={busy} onClick={() => void fetchModels()}>Fetch models</Button>
        </div>
        {models.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {models.map((id) => <Button key={id} size="sm" variant={provider.model === id ? 'default' : 'outline'} onClick={() => { provider.model = id; saveSettingsSoon() }}>{id}</Button>)}
          </div>
        )}
        {latency !== null && <FieldDescription>Listed {models.length} models in {latency} ms.</FieldDescription>}
      </section>
      </div>

      <div className="space-y-5">
      <section className="space-y-3">
        <h3 className="text-sm font-medium">API key</h3>
        <p className="text-xs text-muted-foreground">{hasKey ? 'A key is stored.' : 'No key stored. Local providers often need none.'}</p>
        <div className="flex gap-2">
          <Input type="password" value={key} placeholder={hasKey ? 'Replace stored key' : 'Paste the provider key'}
            autoComplete="off" spellCheck={false} onChange={(event) => setKey(event.target.value)} />
          <Button disabled={!key.trim()} onClick={() => void saveKey()}>Store</Button>
          {hasKey && <Button variant="outline" onClick={() => void invoke('provider_key_clear').then(() => { setHasKey(false); pushToast('Key removed from the keyring.', 'info', 'app') })}>Remove</Button>}
        </div>
        <p className="text-xs text-muted-foreground">The key is written once and never read back into this window.</p>
      </section>

      <section className="space-y-3 border-t pt-4">
        <h3 className="text-sm font-medium">Embedding model</h3>
        <p className="text-xs text-muted-foreground">multilingual-e5-small int8 · 118 MB · {model?.ready ? 'downloaded' : 'not downloaded'}</p>
        {model?.ready && <p className="break-all font-mono text-xs text-muted-foreground">{model.path}</p>}
        {progress && <Progress value={percent ?? 0} />}
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" disabled={busy} onClick={() => void fetchModel(null)}>{busy && <Spinner />}{model?.ready ? 'Re-download' : 'Download'}</Button>
          <Button variant="outline" disabled={busy} onClick={() => void open({ multiple: false, filters: [{ name: 'ONNX model', extensions: ['onnx'] }] }).then((path) => { if (typeof path === 'string') return fetchModel(path) })}>Import file…</Button>
          {model?.ready && <Button variant="outline" disabled={busy} onClick={() => void invoke<string>('model_verify').then((sha) => pushToast(`SHA-256 verified: ${sha.slice(0, 12)}…`, 'info', 'app'))}>Verify hash</Button>}
        </div>
        <p className="text-xs text-muted-foreground">Without the model, answers fall back to keyword search.</p>
      </section>
      </div>
    </>
  )
}
