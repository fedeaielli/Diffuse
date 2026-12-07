import { state } from './reactive'
import { invoke } from '@tauri-apps/api/core'
import { DEFAULT_CONFIG, type AppConfig } from '../lib/utils/config'
import { pushToast } from './toasts'

export const settings = state<{ value: AppConfig; loaded: boolean; saving: boolean }>({
  value: structuredClone(DEFAULT_CONFIG),
  loaded: false,
  saving: false,
})

export async function loadSettings() {
  try {
    settings.value = await invoke<AppConfig>('config_get')
  } catch {
    // First run or backend not ready: defaults are valid.
    settings.value = structuredClone(DEFAULT_CONFIG)
  }
  settings.loaded = true
}

let saveTimer: ReturnType<typeof setTimeout> | undefined

/// Settings are written after a short pause, like GitPad.
export function saveSettingsSoon() {
  clearTimeout(saveTimer)
  settings.saving = true
  saveTimer = setTimeout(() => void saveSettingsNow(), 300)
}

export async function saveSettingsNow() {
  clearTimeout(saveTimer)
  try {
    await invoke('config_save', { config: settings.value })
  } catch (error) {
    pushToast(`Could not save settings: ${String(error)}`, 'error', 'app')
  } finally {
    settings.saving = false
  }
}
