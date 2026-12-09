import { type CSSProperties, useEffect, useMemo, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Maximize2Icon, Minimize2Icon, NetworkIcon } from 'lucide-react'
import { forceCenter, forceCollide, forceLink, forceManyBody, forceRadial, forceSimulation, type Simulation, type SimulationNodeDatum } from 'd3-force'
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
  type ReactFlowInstance,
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
type LayoutNode = SimulationNodeDatum & { id: string; relPath: string; degree: number }
interface LayoutLink { source: string; target: string }
interface ProjectLayout {
  sim: Simulation<LayoutNode, undefined>
  nodes: GraphNode[]
  live: boolean
}

// Links join node centers, like Obsidian's straight edges.
const centeredHandle: CSSProperties = {
  width: 1,
  height: 1,
  border: 0,
  opacity: 0,
  background: 'transparent',
  left: '50%',
  top: '50%',
  right: 'auto',
  bottom: 'auto',
  transform: 'translate(-50%, -50%)',
  pointerEvents: 'none',
}

function graphNodes(
  simNodes: LayoutNode[],
  projectId: number,
  hovered: string | null,
  neighbors: Set<string>,
): GraphNode[] {
  return simNodes.map((node) => ({
    id: node.id,
    type: 'file',
    position: { x: node.x ?? 0, y: node.y ?? 0 },
    data: {
      relPath: node.relPath,
      projectId,
      degree: node.degree,
      highlighted: node.id === hovered,
      dimmed: hovered !== null && !neighbors.has(node.id),
    },
  }))
}

function buildLayout(graph: ProjectGraphData, projectId: number): ProjectLayout {
  const degree = new Map<string, number>()
  for (const link of graph.edges) {
    degree.set(link.source, (degree.get(link.source) ?? 0) + 1)
    degree.set(link.target, (degree.get(link.target) ?? 0) + 1)
  }
  const simNodes: LayoutNode[] = graph.nodes.map((file) => ({
    id: file.relPath,
    relPath: file.relPath,
    degree: degree.get(file.relPath) ?? 0,
  }))
  const simLinks: LayoutLink[] = graph.edges.map((link) => ({ source: link.source, target: link.target }))
  const sim = forceSimulation<LayoutNode>(simNodes)
    .force('link', forceLink<LayoutNode, LayoutLink>(simLinks).id((node) => node.id).distance(100).strength(0.4))
    .force('charge', forceManyBody<LayoutNode>().strength(-300))
    .force('center', forceCenter(0, 0))
    // Obsidian's centre force: a weak pull that keeps the graph round
    // instead of letting long link chains stretch it into a column.
    .force('radial', forceRadial<LayoutNode>(0, 0, 0).strength(0.05))
    .force('collide', forceCollide<LayoutNode>().radius((node) => 28 + Math.sqrt(node.degree) * 3))
    .alphaDecay(0.04)
    .stop()
  // Live ticking repaints every frame; on very large vaults the static
  // precompute is cheaper.
  // shortcut: no live sim above 400 nodes, revisit if huge graphs need motion.
  const live = graph.nodes.length <= 400 && !window.matchMedia('(prefers-reduced-motion: reduce)').matches
  // Pre-settle just enough for fitView; the rest runs in ProjectGraphButton
  // so the graph visibly finds its shape on open.
  for (let tick = 0; tick < (live ? 25 : 300); tick++) sim.tick()
  if (live) {
    // Push the settled layout outwards, then let the simulation pull it back:
    // a visible, physics-driven settle instead of a frozen graph.
    for (const node of simNodes) {
      node.x = (node.x ?? 0) * 1.25
      node.y = (node.y ?? 0) * 1.25
    }
    sim.alpha(0.8)
  }
  return { sim, nodes: graphNodes(simNodes, projectId, null, new Set()), live }
}

function pointerOf(event: MouseEvent | TouchEvent) {
  if ('changedTouches' in event) {
    const touch = event.changedTouches[0]
    return { x: touch?.clientX ?? 0, y: touch?.clientY ?? 0 }
  }
  return { x: event.clientX, y: event.clientY }
}

function FileNode({ data }: NodeProps<GraphNode>) {
  const file = data as NodeData
  const zoom = useViewportStore((state) => state.transform[2])
  // Like Obsidian's text fade threshold: labels drop out when zoomed out
  // instead of piling on top of each other.
  const labelOpacity = Math.min(1, Math.max(0, (zoom - 0.35) / 0.35))
  const size = 6 + Math.min(14, Math.sqrt(file.degree) * 3.5)
  const name = file.relPath.split('/').at(-1) ?? file.relPath
  const label = name.replace(/\.(md|markdown)$/i, '')
  return (
    <div className="relative motion-safe:transition-opacity motion-safe:duration-150" style={{ width: size, height: size, opacity: file.dimmed ? 0.15 : 1 }}>
      <Handle type="target" position={Position.Left} style={centeredHandle} />
      <Handle type="source" position={Position.Right} style={centeredHandle} />
      <button
        type="button"
        aria-label={`Open ${file.relPath}`}
        title={file.relPath}
        className="block size-full rounded-full border motion-safe:transition-colors motion-safe:duration-150"
        style={{
          backgroundColor: file.highlighted ? 'var(--foreground)' : 'var(--muted-foreground)',
          borderColor: 'var(--background)',
        }}
        onClick={() => openFilePreview(file.projectId, file.relPath)}
      />
      <span
        className={cn(
          'absolute top-1/2 left-full ml-1.5 -translate-y-1/2 whitespace-nowrap text-[11px] leading-none motion-safe:transition-opacity motion-safe:duration-150',
          file.highlighted ? 'text-foreground' : 'text-muted-foreground',
        )}
        style={{ opacity: labelOpacity }}
      >
        {label}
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

  const [nodes, setNodes, onNodesChange] = useNodesState<GraphNode>([])
  const layout = useMemo(() => (graph ? buildLayout(graph, projectId) : null), [graph, projectId])
  const flowRef = useRef<ReactFlowInstance<GraphNode, Edge> | null>(null)
  const fitOnEndRef = useRef(false)
  const dragRef = useRef<{ id: string; x: number; y: number; px: number; py: number } | null>(null)
  useEffect(() => { if (layout) setNodes(layout.nodes) }, [layout, setNodes])

  const hoverRef = useRef<{ hovered: string | null; neighbors: Set<string> }>({ hovered: null, neighbors: new Set() })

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
    hoverRef.current = { hovered, neighbors }
    setNodes((current) => current.map((node) => ({
      ...node,
      data: {
        ...node.data,
        highlighted: node.id === hovered,
        dimmed: hovered !== null && !neighbors.has(node.id),
      },
    })))
  }, [hovered, neighbors, setNodes])

  useEffect(() => {
    if (!open || !layout?.live) return
    const sim = layout.sim
    const simById = new Map(sim.nodes().map((node) => [node.id, node]))
    // Merge into the current nodes instead of replacing them: React Flow
    // keeps measured sizes and drag state on the same objects.
    const onTick = () => setNodes((current) => current.map((node) => {
      const simNode = simById.get(node.id)
      if (!simNode) return node
      const { hovered: active, neighbors: near } = hoverRef.current
      return {
        ...node,
        position: { x: simNode.x ?? 0, y: simNode.y ?? 0 },
        data: {
          ...node.data,
          highlighted: node.id === active,
          dimmed: active !== null && !near.has(node.id),
        },
      }
    }))
    // The camera is fitted on the expanded layout, so refit once when the
    // graph has settled. A later drag re-heats the sim but must not move it.
    const onEnd = () => {
      if (!fitOnEndRef.current) return
      fitOnEndRef.current = false
      void flowRef.current?.fitView({ padding: 0.25, duration: 300 })
    }
    fitOnEndRef.current = true
    sim.on('tick', onTick)
    sim.on('end', onEnd)
    sim.restart()
    return () => {
      sim.stop()
      sim.on('tick', null)
      sim.on('end', null)
    }
  }, [open, layout, setNodes])

  const edges = useMemo<Edge[]>(() => (graph?.edges ?? []).map((link, index) => {
    const active = hovered !== null && (link.source === hovered || link.target === hovered)
    const faded = hovered !== null && !active
    return {
      id: `link-${index}`,
      source: link.source,
      target: link.target,
      type: 'straight',
      style: {
        stroke: active ? 'var(--foreground)' : 'var(--muted-foreground)',
        strokeWidth: active ? 1.5 : 1,
        opacity: faded ? 0.12 : active ? 0.85 : 0.35,
        transition: 'opacity 150ms, stroke 150ms, stroke-width 150ms',
      },
    }
  }), [graph, hovered])

  const startDrag = (event: MouseEvent | TouchEvent, node: GraphNode) => {
    if (!layout?.live) return
    const sim = layout.sim
    const target = sim.nodes().find((item) => item.id === node.id)
    if (!target) return
    const point = pointerOf(event)
    const x = target.x ?? node.position.x
    const y = target.y ?? node.position.y
    dragRef.current = { id: node.id, x, y, px: point.x, py: point.y }
    target.fx = x
    target.fy = y
    sim.alpha(0.3).alphaTarget(0.3).restart()
  }

  // Drive the simulation from the pointer, not from node.position: the
  // controlled tick can otherwise swallow part of React Flow's drag delta.
  const dragNode = (event: MouseEvent | TouchEvent, node: GraphNode) => {
    if (!layout?.live) return
    const drag = dragRef.current
    if (!drag || drag.id !== node.id) return
    const target = layout.sim.nodes().find((item) => item.id === node.id)
    if (!target) return
    const point = pointerOf(event)
    const zoom = flowRef.current?.getZoom() ?? 1
    target.fx = drag.x + (point.x - drag.px) / zoom
    target.fy = drag.y + (point.y - drag.py) / zoom
  }

  const endDrag = (node: GraphNode) => {
    if (!layout?.live) return
    const target = layout.sim.nodes().find((item) => item.id === node.id)
    if (target) {
      target.fx = null
      target.fy = null
    }
    dragRef.current = null
    layout.sim.alphaTarget(0)
  }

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
                    {nodes.length === 0 ? (
                      <p className="p-4 text-sm text-muted-foreground">Loading…</p>
                    ) : (
                      <ReactFlow
                        key={expanded ? 'fullscreen' : 'windowed'}
                        nodes={nodes}
                        edges={edges}
                        nodeTypes={nodeTypes}
                        onInit={(instance) => { flowRef.current = instance }}
                        onNodesChange={onNodesChange}
                        onNodeMouseEnter={(_, node) => setHovered(node.id)}
                        onNodeMouseLeave={() => setHovered(null)}
                        onNodeDragStart={startDrag}
                        onNodeDrag={dragNode}
                        onNodeDragStop={(_, node) => endDrag(node)}
                        fitView
                        fitViewOptions={{ padding: 0.3 }}
                        nodeOrigin={[0.5, 0.5]}
                        minZoom={0.2}
                        maxZoom={2}
                      >
                        <Background color="var(--border)" gap={28} size={1} />
                        <Controls />
                      </ReactFlow>
                    )}
                  </div>
                )}
        </DialogContent>
      </Dialog>
    </>
  )
}
