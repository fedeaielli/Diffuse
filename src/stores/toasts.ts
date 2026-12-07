// Derived from GitPad (GPL-3.0), commit 327f105.
import { invoke } from '@tauri-apps/api/core'
import { state } from './reactive'

export type ToastKind = 'error' | 'warning' | 'info' | 'success'

export interface Toast {
  id: number
  title?: string
  message: string
  kind: ToastKind
  url?: string
  action?: string
}

export type ToastCategory = 'editor' | 'git' | 'app'

// Sonner owns the display timers and pauses them on hover.
const LIFETIME: Record<ToastKind, number> = {
  info: 2500,
  success: 3000,
  warning: 4500,
  error: 6000,
}
const ACTION_BONUS: Record<ToastKind, number> = {
  info: 1000,
  success: 1000,
  warning: 1500,
  error: 1500,
}

export function toastLifetime(kind: ToastKind, hasAction: boolean): number {
  return LIFETIME[kind] + (hasAction ? ACTION_BONUS[kind] : 0)
}

export function logLine(
  level: 'info' | 'warn' | 'error',
  message: string,
  category: ToastCategory = 'app',
) {
  void invoke('app_log', { level, category, message }).catch(() => {})
}

let seq = 0
export const toasts = state({ items: [] as Toast[] })

/// Transient, non-blocking feedback for failures that have no inline spot.
export function pushToast(
  message: string,
  kind: ToastKind = 'error',
  category: ToastCategory = 'editor',
  opts?: { title?: string; url?: string; action?: string },
) {
  const toast: Toast = { id: ++seq, message, kind, ...opts }
  toasts.items = [...toasts.items, toast].slice(-3)
  logLine(kind === 'error' ? 'error' : kind === 'warning' ? 'warn' : 'info', message, category)
}

export function dismissToast(id: number) {
  toasts.items = toasts.items.filter((toast) => toast.id !== id)
}
