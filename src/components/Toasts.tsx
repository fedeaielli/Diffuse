import { useEffect, useRef } from 'react'
import { toast } from 'sonner'
import { useStore } from '@/stores/reactive'
import { toasts, dismissToast, toastLifetime } from '@/stores/toasts'
import { settings } from '@/stores/settings'
import { openExternal } from '@/lib/utils/open'
import { Toaster } from '@/components/ui/sonner'

export function Toasts() {
  useStore(toasts)
  useStore(settings)
  const sent = useRef(new Set<number>())

  useEffect(() => {
    for (const item of toasts.items) {
      if (sent.current.has(item.id)) continue
      sent.current.add(item.id)
      const options = {
        description: item.title,
        duration: toastLifetime(item.kind, Boolean(item.url)),
        onDismiss: () => dismissToast(item.id),
        action: item.url ? { label: item.action ?? 'Open link', onClick: () => void openExternal(item.url!) } : undefined,
      }
      if (item.kind === 'success') toast.success(item.message, options)
      else if (item.kind === 'warning') toast.warning(item.message, options)
      else if (item.kind === 'error') toast.error(item.message, options)
      else toast.info(item.message, options)
    }
    for (const id of sent.current) {
      if (!toasts.items.some((item) => item.id === id)) sent.current.delete(id)
    }
  }, [toasts.items])

  return (
    <Toaster
      theme={settings.value.appearance.theme === 'vs' ? 'light' : 'dark'}
      position="bottom-right"
      richColors
      closeButton
    />
  )
}
