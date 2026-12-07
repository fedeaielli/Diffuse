import { useEffect, useRef } from 'react'
import { toast, Toaster } from '@/components/ui/toast'
import { useStore } from '@/stores/reactive'
import { toasts, dismissToast, toastLifetime } from '@/stores/toasts'
import { openExternal } from '@/lib/utils/open'

export function Toasts() {
  useStore(toasts)
  const sent = useRef(new Set<number>())

  useEffect(() => {
    for (const item of toasts.items) {
      if (sent.current.has(item.id)) continue
      sent.current.add(item.id)
      toast.add({
        title: item.title,
        description: item.message,
        type: item.kind,
        timeout: toastLifetime(item.kind, Boolean(item.url)),
        onClose: () => dismissToast(item.id),
        actionProps: item.url
          ? { children: item.action ?? 'Open link', onClick: () => void openExternal(item.url!) }
          : undefined,
      })
    }
    for (const id of sent.current) {
      if (!toasts.items.some((item) => item.id === id)) sent.current.delete(id)
    }
  }, [toasts.items])

  return <Toaster />
}
