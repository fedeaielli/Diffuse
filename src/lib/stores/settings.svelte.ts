import { invoke } from '@tauri-apps/api/core'
import { hasTauri } from './app.svelte'

export type Profile = 'compact' | 'standard' | 'roomy' | 'custom'
export type RetrievalMode = 'fts' | 'vector' | 'hybrid'

export type Settings = {
  provider: { preset: string; base_url: string; model: string; vision_model: string }
  generation: {
    profile: Profile
    context_tokens: number
    temperature: number
    max_tokens: number
    system_prompt: string
  }
  retrieval: { top_k: number; expand_neighbors: boolean; mode: RetrievalMode }
  index: { max_file_size_mb: number; exclude: string[]; watcher_paused: boolean }
  advanced: { chunk_size: number; chunk_overlap: number; timeout_secs: number; merge_system: boolean }
  appearance: { theme: string; accent: string }
  vision: { enabled: boolean; consent: Record<string, string> }
}

export type SecretState = { set: boolean; backend: 'keyring' | 'session' | 'env' | 'none' }
export type PromptPreview = {
  system: string
  template: string
  system_tokens: number
  budget_tokens: number
  context_tokens: number
  max_out: number
  top_k: number
}

export const defaults: Settings = {
  provider: {
    preset: 'ollama',
    base_url: 'http://localhost:11434/v1',
    model: 'qwen2.5:1.5b',
    vision_model: '',
  },
  generation: {
    profile: 'standard',
    context_tokens: 4096,
    temperature: 0.2,
    max_tokens: 512,
    system_prompt: '',
  },
  retrieval: { top_k: 6, expand_neighbors: true, mode: 'hybrid' },
  index: { max_file_size_mb: 5, exclude: [], watcher_paused: false },
  advanced: { chunk_size: 320, chunk_overlap: 45, timeout_secs: 600, merge_system: false },
  appearance: { theme: 'cairn-dark', accent: '' },
  vision: { enabled: false, consent: {} },
}

/** Mirrors `Profile::params()` in the core; used only for labels and hints. */
export const profiles: Record<Exclude<Profile, 'custom'>, { context: number; topK: number; maxOut: number; turns: number }> = {
  compact: { context: 2048, topK: 3, maxOut: 320, turns: 1 },
  standard: { context: 4096, topK: 6, maxOut: 512, turns: 4 },
  roomy: { context: 8192, topK: 10, maxOut: 768, turns: 6 },
}

export const settings = $state<{ value: Settings; saving: boolean; error: string }>({
  value: structuredClone(defaults),
  saving: false,
  error: '',
})

export const secret = $state<SecretState>({ set: false, backend: 'none' })
export const preview = $state<{ data: PromptPreview | null }>({ data: null })

let timer: ReturnType<typeof setTimeout> | null = null

export async function loadSettings() {
  if (!hasTauri) {
    settings.value = structuredClone(defaults)
    return
  }
  settings.value = await invoke<Settings>('settings_get')
  await Promise.all([refreshSecret(), refreshPreview()])
}

export async function refreshSecret() {
  if (!hasTauri) return
  secret.set = false
  secret.backend = 'none'
  Object.assign(secret, await invoke<SecretState>('secret_has'))
}

export async function saveKey(key: string | null) {
  if (!hasTauri) return
  Object.assign(secret, await invoke<SecretState>('secret_set', { key }))
}

export async function refreshPreview() {
  if (!hasTauri) return
  try {
    preview.data = await invoke<PromptPreview>('prompt_preview')
  } catch {
    preview.data = null
  }
}

export function update(mutate: (s: Settings) => void) {
  mutate(settings.value)
  if (timer) clearTimeout(timer)
  timer = setTimeout(() => void flushSettings(), 300)
}

/** The debounce must not swallow the last edit when the window closes. */
export async function flushSettings() {
  if (timer) {
    clearTimeout(timer)
    timer = null
  }
  if (!hasTauri) return
  settings.saving = true
  try {
    settings.value = await invoke<Settings>('settings_set', { settings: settings.value })
    settings.error = ''
    await refreshPreview()
  } catch (e) {
    settings.error = String(e)
  } finally {
    settings.saving = false
  }
}

if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', () => void flushSettings())
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') void flushSettings()
  })
}
