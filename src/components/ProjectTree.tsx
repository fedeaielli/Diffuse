import { useState } from 'react'
import { ChevronRightIcon, FileIcon, FileTextIcon } from 'lucide-react'
import type { FileEntry } from '@/stores/projects'
import { openFilePreview } from '@/stores/ui'
import { Button } from '@/components/ui/button'

interface Node { name: string; path: string; dir: boolean; children: Node[]; file?: FileEntry }

function build(list: FileEntry[]): Node[] {
  const root: Node = { name: '', path: '', dir: true, children: [] }
  const byPath = new Map<string, Node>([['', root]])
  for (const file of list) {
    const parts = file.relPath.split('/')
    let node = root
    parts.forEach((part, index) => {
      const path = parts.slice(0, index + 1).join('/')
      let next = byPath.get(path)
      if (!next) {
        next = { name: part, path, dir: index < parts.length - 1, children: [] }
        byPath.set(path, next)
        node.children.push(next)
      }
      if (index === parts.length - 1) next.file = file
      node = next
    })
  }
  const sort = (nodes: Node[]) => {
    nodes.sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1))
    for (const node of nodes) sort(node.children)
  }
  sort(root.children)
  return root.children
}

export function ProjectTree({ files, projectId }: { files: FileEntry[]; projectId: number }) {
  const [expanded, setExpanded] = useState<string[]>([])
  const rows: { depth: number; node: Node }[] = []
  const walk = (nodes: Node[], depth: number) => {
    for (const node of nodes) {
      rows.push({ depth, node })
      if (node.dir && expanded.includes(node.path)) walk(node.children, depth + 1)
    }
  }
  walk(build(files), 0)

  return (
    <ul className="space-y-0.5" role="tree">
      {rows.map(({ depth, node }) => (
        <li key={node.path} role="treeitem" aria-expanded={node.dir ? expanded.includes(node.path) : undefined}>
          <Button
            variant="ghost" size="sm"
            className="h-auto w-full justify-start gap-1 py-1 text-xs font-normal"
            style={{ paddingLeft: `${depth * 12 + 4}px` }}
            onClick={() => node.dir
              ? setExpanded((old) => old.includes(node.path) ? old.filter((p) => p !== node.path) : [...old, node.path])
              : openFilePreview(projectId, node.file!.relPath)}
          >
            {node.dir
              ? <ChevronRightIcon className={`size-3.5 shrink-0 transition-transform ${expanded.includes(node.path) ? 'rotate-90' : ''}`} />
              : node.file?.kind === 'pdf' || node.file?.kind === 'markdown'
                ? <FileTextIcon className="size-3.5 shrink-0" />
                : <FileIcon className="size-3.5 shrink-0" />}
            <span className="truncate">{node.name}</span>
            {!node.dir && <span className={`ml-auto size-1.5 shrink-0 rounded-full ${node.file?.status === 'indexed' ? 'bg-emerald-500' : node.file?.status === 'error' ? 'bg-destructive' : 'bg-muted-foreground/50'}`} title={node.file?.error ?? node.file?.status} />}
          </Button>
        </li>
      ))}
    </ul>
  )
}
