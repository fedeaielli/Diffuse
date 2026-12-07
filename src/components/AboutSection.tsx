import { Badge } from '@/components/ui/badge'

export function AboutSection() {
  return (
    <>
      <div className="space-y-5 text-sm">
      <div className="flex items-center gap-3">
        <svg viewBox="0 0 16 16" className="size-8 text-primary" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1">
          {[1.8, 4.6, 7.2].map((r) => <circle key={r} cx="8" cy="8" r={r} />)}
        </svg>
        <div>
          <p className="font-semibold">Diffuse</p>
          <p className="text-xs text-muted-foreground">Local-first RAG for your own files</p>
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        <Badge variant="outline">GPL-3.0-only</Badge>
        <Badge variant="outline">Tauri 2</Badge>
        <Badge variant="outline">React 19 + shadcn/ui</Badge>
      </div>
      </div>
      <div className="min-w-0">
      <section className="space-y-1 text-xs text-muted-foreground">
        <h3 className="text-sm font-medium text-foreground">Credits</h3>
        <p>GitPad (GPL-3.0) — design language and tokens.</p>
        <p>shadcn/ui (MIT) — base components and AI Elements patterns.</p>
        <p>Hanken Grotesk (OFL), Lucide (ISC), fastembed (Apache-2.0), PDFium (BSD-3), e5-small (MIT).</p>
      </section>
      </div>
    </>
  )
}
