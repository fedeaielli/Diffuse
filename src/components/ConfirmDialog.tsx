import { useStore } from '@/stores/reactive'
import { confirmState, settleConfirm } from '@/stores/confirm'
import {
  AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent,
  AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle,
} from '@/components/ui/alert-dialog'

export function ConfirmDialog() {
  useStore(confirmState)
  const pending = confirmState.current
  return (
    <AlertDialog open={pending !== null} onOpenChange={(next) => { if (!next) settleConfirm(false) }}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{pending?.title ?? ''}</AlertDialogTitle>
          <AlertDialogDescription>{pending?.message ?? ''}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel onClick={() => settleConfirm(false)}>{pending?.cancelLabel ?? 'Cancel'}</AlertDialogCancel>
          <AlertDialogAction onClick={() => settleConfirm(true)}>{pending?.confirmLabel ?? 'Confirm'}</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
