export interface AppConfig {
  version: 3
  appearance: { theme: string; accent: string; uiFontSize: number }
  provider: {
    preset: string
    baseUrl: string
    model: string
    temperature: number
    topP: number
    allowPrivateHttp: boolean
  }
  retrieval: {
    profile: string
    contextWindow: number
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
    projectsOpen: boolean
    expandedProjects: number[]
  }
  profile: { name: string; initials: string }
  onboarded: boolean
}

export const DEFAULT_CONFIG: AppConfig = {
  version: 3,
  appearance: { theme: 'dark', accent: '#0078d4', uiFontSize: 16 },
  provider: {
    preset: 'ollama',
    baseUrl: 'http://localhost:11434/v1',
    model: 'qwen3:1.7b',
    temperature: 0.2,
    topP: 0.9,
    allowPrivateHttp: false,
  },
  retrieval: {
    profile: 'standard',
    contextWindow: 4096,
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
    chunkTokens: 256,
    overlapTokens: 32,
    excludes: [],
  },
  ui: {
    sidebarOpen: true,
    sidebarWidth: 260,
    rightPanelOpen: true,
    rightPanelWidth: 320,
    projectsOpen: true,
    expandedProjects: [],
  },
  profile: { name: 'You', initials: 'DF' },
  onboarded: false,
}

export interface ProfileBudget {
  contextWindow: number
  topK: number
  maxOutput: number
  historyTurns: number
}

/// Mirrors `Retrieval::budget` in the Rust core so the context meter shows the
/// same numbers the query actually uses.
export function budgetOf(retrieval: AppConfig['retrieval']): ProfileBudget {
  switch (retrieval.profile) {
    case 'compact':
      return { contextWindow: 2048, topK: 3, maxOutput: 320, historyTurns: 1 }
    case 'roomy':
      return { contextWindow: 8192, topK: 10, maxOutput: 2048, historyTurns: 6 }
    case 'custom':
      return {
        contextWindow: Math.min(32768, Math.max(1024, retrieval.contextWindow)),
        topK: Math.min(12, Math.max(1, retrieval.topK)),
        maxOutput: Math.min(4096, Math.max(128, retrieval.maxOutput)),
        historyTurns: Math.min(10, retrieval.historyTurns),
      }
    default:
      return { contextWindow: 4096, topK: 6, maxOutput: 1024, historyTurns: 4 }
  }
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
