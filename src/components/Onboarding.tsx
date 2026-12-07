import { useState } from 'react'
import { Channel, invoke } from '@tauri-apps/api/core'
import { useStore } from '@/stores/reactive'
import { settings, saveSettingsNow } from '@/stores/settings'
import { projects, addProject, startIndex } from '@/stores/projects'
import { pushToast } from '@/stores/toasts'
import { PROVIDER_PRESETS } from '@/lib/utils/config'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Field, FieldLabel, FieldDescription } from '@/components/ui/field'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Progress } from '@/components/ui/progress'
import { Spinner } from '@/components/ui/spinner'

export function Onboarding() {
  useStore(settings)
  const [step, setStep] = useState(0)
  const [busy, setBusy] = useState(false)
  const [progress, setProgress] = useState(0)
  const provider = settings.value.provider

  function finish() {
    settings.value.onboarded = true
    void saveSettingsNow()
  }

  async function downloadModel() {
    setBusy(true)
    const channel = new Channel<[number, number | null]>()
    channel.onmessage = ([done, total]) => setProgress(total ? Math.round((done / total) * 100) : 0)
    try {
      await invoke('model_fetch', { source: null, progress: channel })
      pushToast('Embedding model ready.', 'success', 'app')
      if (projects.activeId !== null) void startIndex(projects.activeId)
    } catch (error) { pushToast(String(error), 'error', 'app') }
    finally { setBusy(false); finish() }
  }

  return (
    <Dialog open={!settings.value.onboarded}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Welcome to Diffuse</DialogTitle>
          <DialogDescription>Three steps to ask questions about your files. Nothing leaves this machine.</DialogDescription>
        </DialogHeader>
        {step === 0 && (
          <div className="space-y-3">
            <p className="text-sm">Pick a folder to index. The backend checks that it is safe.</p>
            <div className="flex flex-wrap gap-2">
              <Button onClick={() => void addProject().then((project) => { if (project) setStep(1) })}>Add a project folder</Button>
              <Button variant="ghost" onClick={finish}>Skip for now</Button>
            </div>
          </div>
        )}
        {step === 1 && (
          <div className="space-y-3">
            <Field><FieldLabel>Provider</FieldLabel>
              <Select value={provider.preset} onValueChange={(id) => {
                const preset = PROVIDER_PRESETS.find((item) => item.id === id)
                if (preset && id) { provider.preset = id; provider.baseUrl = preset.baseUrl; saveSettingsNow() }
              }}>
                <SelectTrigger><SelectValue /></SelectTrigger>
                <SelectContent>{PROVIDER_PRESETS.map((preset) => <SelectItem key={preset.id} value={preset.id}>{preset.label}</SelectItem>)}</SelectContent>
              </Select>
            </Field>
            <Field><FieldLabel>Model id</FieldLabel><Input value={provider.model} onChange={(event) => { provider.model = event.target.value; saveSettingsNow() }} /></Field>
            <FieldDescription>Local endpoints usually need no API key; cloud providers do.</FieldDescription>
            <div className="flex gap-2"><Button variant="outline" onClick={() => setStep(0)}>Back</Button><Button onClick={() => setStep(2)}>Next</Button></div>
          </div>
        )}
        {step === 2 && (
          <div className="space-y-3">
            <p className="text-sm">Download the local embedding model (118 MB) or skip and use keyword search only.</p>
            {progress > 0 && <Progress value={progress} />}
            <DialogFooter>
              <Button variant="ghost" onClick={finish}>Skip</Button>
              <Button disabled={busy} onClick={() => void downloadModel()}>{busy && <Spinner />} Download</Button>
            </DialogFooter>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}
