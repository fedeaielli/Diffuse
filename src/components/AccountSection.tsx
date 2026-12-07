import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { save } from '@tauri-apps/plugin-dialog'
import { DownloadIcon, Trash2Icon } from 'lucide-react'
import { useStore } from '@/stores/reactive'
import { settings, saveSettingsSoon } from '@/stores/settings'
import { clearChats } from '@/stores/chats'
import { loadProjects } from '@/stores/projects'
import { confirmDialog } from '@/stores/confirm'
import { pushToast } from '@/stores/toasts'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Field, FieldLabel, FieldDescription } from '@/components/ui/field'
import { Switch } from '@/components/ui/switch'

interface Stats { dataDir: string; modelsDir: string; dbBytes: number; modelBytes: number }

function format(bytes: number) {
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${bytes} B`
}

export function AccountSection() {
  useStore(settings)
  const [stats, setStats] = useState<Stats | null>(null)
  const [removeModel, setRemoveModel] = useState(false)

  useEffect(() => { void invoke<Stats>('data_stats').then(setStats).catch(() => {}) }, [])

  async function exportSettings() {
    const path = await save({ defaultPath: 'diffuse-settings.json', filters: [{ name: 'JSON', extensions: ['json'] }] })
    if (typeof path !== 'string') return
    try { await invoke('settings_export', { path }); pushToast('Settings exported (no keys).', 'success', 'app') }
    catch (error) { pushToast(String(error), 'error', 'app') }
  }

  async function reset() {
    const ok = await confirmDialog({ title: 'Reset local data?', message: 'Index, chats and settings are removed. This cannot be undone.', kind: 'error', confirmLabel: 'Reset' })
    if (!ok) return
    try {
      await invoke('data_reset', { removeModel })
      clearChats()
      await loadProjects()
      setStats(await invoke<Stats>('data_stats'))
      pushToast('Local data reset.', 'info', 'app')
    } catch (error) { pushToast(String(error), 'error', 'app') }
  }

  const profile = settings.value.profile
  return (
    <>
      <div className="space-y-5">
      <section className="space-y-3">
        <h3 className="text-sm font-medium">Local profile</h3>
        <div className="flex items-center gap-3">
          <Avatar><AvatarFallback>{profile.initials || profile.name.slice(0, 2).toUpperCase()}</AvatarFallback></Avatar>
          <Field className="flex-1">
            <FieldLabel>Display name</FieldLabel>
            <Input value={profile.name} onChange={(event) => {
              profile.name = event.target.value
              profile.initials = profile.name.trim().split(/\s+/).map((part) => part[0] ?? '').join('').slice(0, 2).toUpperCase() || 'DF'
              saveSettingsSoon()
            }} />
          </Field>
        </div>
        <FieldDescription>No cloud account, no telemetry.</FieldDescription>
      </section>
      </div>
      <div className="space-y-5">
      <section className="space-y-2">
        <h3 className="text-sm font-medium">Data</h3>
        <p className="break-all text-xs text-muted-foreground">
          {stats ? `Data: ${stats.dataDir} · Models: ${stats.modelsDir} · DB ${format(stats.dbBytes)} · Model ${format(stats.modelBytes)}` : 'Reading data…'}
        </p>
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onClick={() => void exportSettings()}><DownloadIcon /> Export settings</Button>
          <Button variant="destructive" size="sm" onClick={() => void reset()}><Trash2Icon /> Reset local data</Button>
        </div>
        <label className="flex items-center gap-2 text-sm">
          <Switch checked={removeModel} onCheckedChange={setRemoveModel} /> Also remove the downloaded embedding model
        </label>
      </section>
      </div>
    </>
  )
}
