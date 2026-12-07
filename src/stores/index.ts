import { state } from './reactive'
export const indexState = state({
  status: 'idle' as 'idle' | 'indexing' | 'paused' | 'error',
  projectId: null as number | null,
  done: 0,
  total: 0,
  file: '',
  startedAt: null as number | null,
  chunks: 0,
  modelReady: false,
  error: '',
})
