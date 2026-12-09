import { useEffect, useMemo, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Maximize2Icon, Minimize2Icon, NetworkIcon } from 'lucide-react'
import { forceCenter, forceCollide, forceLink, forceManyBody, forceSimulation, type SimulationNodeDatum } from 'd3-force'
import {
  Background,
  Controls,
  Handle,
  Position,
  ReactFlow,
  useNodesState,
  useViewportStore,
  type Edge,
  type Node,
  type NodeProps,
  type NodeTypes,
} from '@xyflow/react'
import '@xyflow/react/dist/style.css'
import { cn } from 'cn'
import { useStore } from '@/stores/reactive'
import { openFilePreview, ui } from '@/stores/ui'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog'

interface GraphFile { relPath: string; kind: string }
interface GraphLink { source: string; target: string }
interface ProjectGraphData { nodes: GraphFile[]; edges: GraphLink[] }

interface NodeData extends Record<string, unknown> {
  relPath: string
  projectId: number
  degree: number
  highlighted: boolean
  dimmed: boolean
}
type GraphNode = Node<NodeData>
type LayoutNode = SimulationNodeDatum & { id: string; relPath: string; kind: string; degree: number }

function FileNode({ data }: NodeProps<GraphNode>) {
  const file = data as NodeData
  const zoom = useViewportStore((state) => state.transform[2])
  // Like Obsidian's text fade threshold: labels drop out when zoomed out
  // instead of piling on top of each other.
  const labelOpacity = Math.min(1, Math.max(0, (zoom - 0.5) / 0.4))
  const size = 6 + Math.min(14, Math.sqrt(file.degree) * 3.5)
  return (
    <div className="relative" style={{ width: size, height: size, opacity: file.dimmed ? 0.15 : 1 }}>
      <Handle type="target" position={Position.Left} style={{ width: 1, height: 1, opacity: 0, border: 0, background: 'transparent' }} />
      <Handle type="source" position={Position.Right} style={{ width: 1, height: 1, opacity: 0, border: 0, background: 'transparent' }} />
      <button
        type="button"
        aria-label={`Open ${file.relPath}`}
        title={file.relPath}
        className="block size-full rounded-full border"
        style={{
          backgroundColor: file.highlighted ? 'var(--foreground)' : 'var(--muted-foreground)',
          borderColor: 'var(--background)',
        }}
        onClick={() => openFilePreview(file.projectId, file.relPath)}
      />
      <span
        className={cn(
          'absolute top-1/2 left-full ml-1.5 -translate-y-1/2 whitespace-nowrap text-xs leading-none motion-safe:transition-opacity',
          file.highlighted ? 'text-foreground' : 'text-muted-foreground',
        )}
        style={{ opacity: labelOpacity }}
      >
        {file.relPath.split('/').at(-1)}
      </span>
    </div>
  )
}

const nodeTypes: NodeTypes = { file: FileNode }

export function ProjectGraphButton({ projectId }: { projectId: number }) {
  useStore(ui)
  const [open, setOpen] = useState(false)
  const [fullscreen, setFullscreen] = useState(false)
  const [hovered, setHovered] = useState<string | null>(null)
  const [graph, setGraph] = useState<ProjectGraphData | null>(null)
  const [error, setError] = useState('')
  // A narrow window keeps the link list, so fullscreen would only show it
  // bigger.
  const expanded = fullscreen && !ui.narrow

  useEffect(() => {
    if (!open) return
    let active = true
    setGraph(null)
    setError('')
    setHovered(null)
    void invoke<ProjectGraphData>('project_graph', { projectId })
      .then((result) => { if (active) setGraph(result) })
      .catch((cause) => { if (active) setError(String(cause)) })
    return () => { active = false }
  }, [open, projectId])

  const initialNodes = useMemo<GraphNode[]>(() => {
    if (!graph) return []
    const degree = new Map<string, number>()
    for (const link of graph.edges) {
      degree.set(link.source, (degree.get(link.source) ?? 0) + 1)
      degree.set(link.target, (degree.get(link.target) ?? 0) + 1)
    }
    const simNodes: LayoutNode[] = graph.nodes.map((file) => ({
      id: file.relPath,
      relPath: file.relPath,
      kind: file.kind,
      degree: degree.get(file.relPath) ?? 0,
    }))
    const simLinks = graph.edges.map((link) => ({ source: link.source, target: link.target }))
    const simulation = forceSimulation(simNodes)
      .force('link', forceLink(simLinks).id((node) => (node as LayoutNode).id).distance(90).strength(0.4))
      .force('charge', forceManyBody().strength(-260))
      .force('center', forceCenter(0, 0))
      .force('collide', forceCollide(30))
      .stop()
    for (let tick = 0; tick < 300; tick++) simulation.tick()
    return simNodes.map((node) => ({
      id: node.id,
      type: 'file',
      position: { x: node.x ?? 0, y: node.y ?? 0 },
      data: {
        relPath: node.relPath,
        projectId,
        degree: node.degree,
        highlighted: false,
        dimmed: false,
      },
    }))
  }, [graph, projectId])

  const [nodes, setNodes, onNodesChange] = useNodesState<GraphNode>(initialNodes)
  useEffect(() => { setNodes(initialNodes) }, [initialNodes, setNodes])

  const neighbors = useMemo(() => {
    const found = new Set<string>()
    if (!hovered || !graph) return found
    found.add(hovered)
    for (const link of graph.edges) {
      if (link.source === hovered) found.add(link.target)
      if (link.target === hovered) found.add(link.source)
    }
    return found
  }, [hovered, graph])

  useEffect(() => {
    setNodes((current) => current.map((node) => ({
      ...node,
      data: {
        ...node.data,
        highlighted: node.id === hovered,
        dimmed: hovered !== null && !neighbors.has(node.id),
      },
    })))
  }, [hovered, neighbors, setNodes])

  const edges = useMemo<Edge[]>(() => (graph?.edges ?? []).map((link, index) => {
    const active = hovered !== null && (link.source === hovered || link.target === hovered)
    const faded = hovered !== null && !active
    return {
      id: `link-${index}`,
      source: link.source,
      target: link.target,
      style: {
        stroke: active ? 'var(--foreground)' : 'var(--muted-foreground)',
        strokeWidth: active ? 1.5 : 1,
        opacity: faded ? 0.12 : active ? 0.85 : 0.35,
      },
    }
  }), [graph, hovered])

  return (
    <>
      <Button variant="outline" size="sm" onClick={() => setOpen(true)}><NetworkIcon /> Link graph</Button>
      <Dialog open={open} onOpenChange={(next) => { setOpen(next); if (!next) setFullscreen(false) }}>
        <DialogContent
          className={cn(
            'max-w-5xl sm:max-w-5xl',
            expanded && 'flex h-[calc(100dvh-1rem)] w-[calc(100vw-1rem)] max-w-none flex-col sm:max-w-none',
          )}
        >
          <DialogHeader className="flex-row items-center justify-between gap-2 pr-12">
            <DialogTitle>Link graph</DialogTitle>
            {!ui.narrow && graph && graph.edges.length > 0 && (
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={expanded ? 'Exit fullscreen' : 'Fullscreen'}
                aria-pressed={expanded}
                onClick={() => setFullscreen((value) => !value)}
              >
                {expanded ? <Minimize2Icon /> : <Maximize2Icon />}
              </Button>
            )}
          </DialogHeader>
          {error ? <p className="text-sm text-destructive">{error}</p>
            : !graph ? <p className="text-sm text-muted-foreground">Loading…</p>
              : graph.edges.length === 0
                ? <p className="text-sm text-muted-foreground">No [[wiki links]] between indexed Markdown files yet.</p>
                : ui.narrow ? (
                  <ul className="space-y-1 text-xs">
                    {graph.edges.map((link, index) => (
                      <li key={index} className="flex items-center gap-1">
                        <Button variant="ghost" size="sm" onClick={() => openFilePreview(projectId, link.source)}>{link.source}</Button>
                        <span className="text-muted-foreground">→</span>
                        <Button variant="ghost" size="sm" onClick={() => openFilePreview(projectId, link.target)}>{link.target}</Button>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <div className={expanded ? 'min-h-0 flex-1 rounded-md border' : 'h-[60vh] rounded-md border'}>
                    <ReactFlow
                      key={expanded ? 'fullscreen' : 'windowed'}
                      nodes={nodes}
                      edges={edges}
                      nodeTypes={nodeTypes}
                      onNodesChange={onNodesChange}
                      onNodeMouseEnter={(_, node) => setHovered(node.id)}
                      onNodeMouseLeave={() => setHovered(null)}
                      fitView
                      fitViewOptions={{ padding: 0.2 }}
                      nodeOrigin={[0.5, 0.5]}
                      minZoom={0.2}
                      maxZoom={2}
                    >
                      <Background color="var(--border)" gap={28} size={1} />
                      <Controls />
                    </ReactFlow>
                  </div>
                )}
        </DialogContent>
      </Dialog>
    </>
  )
}
