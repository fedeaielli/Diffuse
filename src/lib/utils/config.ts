export interface AppConfig {
  version: 1
  appearance: { theme: string; accent: string; uiFontSize: number }
  provider: {
    preset: string
    baseUrl: string
    model: string
    temperature: number
    topP: number
  }
  retrieval: {
    profile: string
    topK: number
    maxOutput: number
    historyTurns: number
    minTermHits: number
    mode: string
  }
  indexing: {
    watch: boolean
    debounceMs: number
    maxTextBytes: number
    maxPdfBytes: number
    chunkTokens: number
    overlapTokens: number
    excludes: string[]
  }
  ui: {
    sidebarOpen: boolean
    sidebarWidth: number
    rightPanelOpen: boolean
    rightPanelWidth: number
  }
}

export const DEFAULT_CONFIG: AppConfig = {
  version: 1,
  appearance: { theme: 'dark', accent: '#0078d4', uiFontSize: 14 },
  provider: {
    preset: 'ollama',
    baseUrl: 'http://localhost:11434/v1',
    model: 'qwen3:1.7b',
    temperature: 0.2,
    topP: 0.9,
  },
  retrieval: {
    profile: 'standard',
    topK: 6,
    maxOutput: 512,
    historyTurns: 4,
    minTermHits: 1,
    mode: 'hybrid',
  },
  indexing: {
    watch: true,
    debounceMs: 500,
    maxTextBytes: 2_097_152,
    maxPdfBytes: 104_857_600,
    chunkTokens: 320,
    overlapTokens: 45,
    excludes: [],
  },
  ui: {
    sidebarOpen: true,
    sidebarWidth: 260,
    rightPanelOpen: true,
    rightPanelWidth: 320,
  },
}

export const PROVIDER_PRESETS = [
  { id: 'ollama', label: 'Ollama', baseUrl: 'http://localhost:11434/v1' },
  { id: 'llamacpp', label: 'llama.cpp', baseUrl: 'http://localhost:8080/v1' },
  { id: 'lmstudio', label: 'LM Studio', baseUrl: 'http://localhost:1234/v1' },
  { id: 'vllm', label: 'vLLM / Unsloth', baseUrl: 'http://localhost:8000/v1' },
  { id: 'openai', label: 'OpenAI', baseUrl: 'https://api.openai.com/v1' },
  { id: 'openrouter', label: 'OpenRouter', baseUrl: 'https://openrouter.ai/api/v1' },
  { id: 'custom', label: 'Custom', baseUrl: '' },
] as const
