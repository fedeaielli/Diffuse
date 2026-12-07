import { Progress } from '@/components/ui/progress'

// AI Elements pattern: Context = how much of the window a conversation used.
export function ContextMeter({
  used,
  total,
  label,
}: {
  used: number
  total: number
  label?: string
}) {
  const percent = Math.min(100, Math.round((used / Math.max(1, total)) * 100))
  return (
    <div className="space-y-1">
      <Progress value={percent} aria-label={label ?? 'Context used'} />
      <p className="text-xs text-muted-foreground">
        {used.toLocaleString()} / {total.toLocaleString()} tokens
      </p>
    </div>
  )
}
