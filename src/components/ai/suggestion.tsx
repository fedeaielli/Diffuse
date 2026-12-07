import { Button } from '@/components/ui/button'

// AI Elements pattern: Suggestion = a prompt the user can send in one click.
export function Suggestion({ children, onClick }: { children: React.ReactNode; onClick: () => void }) {
  return (
    <Button type="button" variant="outline" size="sm" onClick={onClick} className="justify-start text-left">
      {children}
    </Button>
  )
}
