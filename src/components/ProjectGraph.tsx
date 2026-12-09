import { type CSSProperties, type FocusEvent, type KeyboardEvent, useEffect, useMemo, useRef, useState } from 'react'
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
  type Node as FlowNode,
  type NodeProps,
  type NodeTypes,
  type ReactFlowInstance,
} from '@xyflow/react'
import '@xyflow/react/dist/style.css'
import { cn } from 'cn'
import { useStore } from '@/stores/reactive'
import { openFilePreview, ui } from '@/stores/ui'
import { graphHash, graphPalette } from '@/lib/utils/graph-colors'
import { dedupeLinks, type GraphLink as DedupedLink } from '@/lib/utils/graph-links'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog'

interface GraphFile { relPath: string; kind: string }
interface GraphLink { source: string; target: string }
interface ProjectGraphData { nodes: GraphFile[]; edges: GraphLink[] }

interface NodeData extends Record<string, unknown> {
  relPath: string
  projectId: number
  degree: number
  color: string
  highlighted: boolean
  near: boolean
  dimmed: boolean
}
type GraphNode = FlowNode<NodeData>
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
  colors: Map<string, string>,
  hovered: string | null,
  neighbors: Set<string>,
): GraphNode[] {
  return simNodes.map((node) => ({
    id: node.id,
    type: 'file',
    // Integer coordinates keep the DOM on pixel boundaries while it moves.
    position: { x: Math.round(node.x ?? 0), y: Math.round(node.y ?? 0) },
    data: {
      relPath: node.relPath,
      projectId,
      degree: node.degree,
      color: colors.get(node.relPath) ?? 'var(--muted-foreground)',
      highlighted: node.id === hovered,
      near: hovered !== null && node.id !== hovered && neighbors.has(node.id),
      dimmed: hovered !== null && !neighbors.has(node.id),
    },
  }))
}

function buildLayout(graph: ProjectGraphData, projectId: number, links: DedupedLink[]): ProjectLayout {
  const degree = new Map<string, number>()
  for (const link of links) {
    degree.set(link.source, (degree.get(link.source) ?? 0) + 1)
    degree.set(link.target, (degree.get(link.target) ?? 0) + 1)
  }
  const simNodes: LayoutNode[] = graph.nodes.map((file) => ({
    id: file.relPath,
    relPath: file.relPath,
    degree: degree.get(file.relPath) ?? 0,
  }))
  // d3-force swaps source/target for node objects, so the simulation gets
  // copies; the link objects used for rendering stay strings.
  const simLinks: LayoutLink[] = links.map((link) => ({ source: link.source, target: link.target }))
  const sim = forceSimulation<LayoutNode>(simNodes)
    .force('link', forceLink<LayoutNode, LayoutLink>(simLinks).id((node) => node.id).distance(100).strength(0.4))
    .force('charge', forceManyBody<LayoutNode>().strength(-300))
    .force('center', forceCenter(0, 0))
    // Obsidian's centre force: a weak pull that keeps the graph round
    // instead of letting long link chains stretch it into a column.
    .force('radial', forceRadial<LayoutNode>(0, 0, 0).strength(0.05))
    .force('collide', forceCollide<LayoutNode>().radius((node) => 28 + Math.sqrt(node.degree) * 3))
    // Entrance settle lasts ~1.5s at 60fps; the graph is interactive meanwhile.
    .alphaDecay(0.06)
    .velocityDecay(0.35)
    .stop()
  // Live ticking repaints every frame; on very large vaults the static
  // precompute is cheaper.
  // shortcut: no live sim above 400 nodes, revisit if huge graphs need motion.
  const live = graph.nodes.length <= 400 && !window.matchMedia('(prefers-reduced-motion: reduce)').matches
  // Settle fully before fitView: the camera frames the shape the entrance
  // jitter settles back into, so no late refit is needed.
  for (let tick = 0; tick < 300; tick++) sim.tick()
  if (live) {
    // Nudge every node a different way, then let the simulation pull it back:
    // a soft, organic settle instead of a uniform scale pulse.
    for (const node of simNodes) {
      const seed = graphHash(node.id)
      const angle = ((seed % 360) * Math.PI) / 180
      const distance = 12 + (seed % 17)
      node.x = (node.x ?? 0) + Math.cos(angle) * distance
      node.y = (node.y ?? 0) + Math.sin(angle) * distance
    }
    sim.alpha(0.3)
  }
  const colors = graphPalette(graph.nodes.map((file) => file.relPath))
  return { sim, nodes: graphNodes(simNodes, projectId, colors, null, new Set()), live }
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
  const size = 2 * Math.round((6 + Math.min(14, Math.sqrt(file.degree) * 3.5)) / 2)
  const name = file.relPath.split('/').at(-1) ?? file.relPath
  const label = name.replace(/\.(md|markdown)$/i, '')
  return (
    <div className="relative motion-safe:transition-opacity motion-safe:duration-150 motion-safe:ease-out" style={{ width: size, height: size, opacity: file.dimmed ? 0.3 : 1 }}>
      <Handle type="target" position={Position.Left} style={centeredHandle} />
      <Handle type="source" position={Position.Right} style={centeredHandle} />
      <button
        type="button"
        aria-label={`Open ${file.relPath}`}
        title={file.relPath}
        className={cn(
          'block size-full cursor-grab rounded-full border motion-safe:transition-transform motion-safe:duration-150 motion-safe:ease-out active:cursor-grabbing',
          file.highlighted ? 'scale-125' : file.near && 'scale-105',
        )}
        style={{
          backgroundColor: file.color,
          borderColor: 'var(--background)',
        }}
        onClick={() => openFilePreview(file.projectId, file.relPath)}
      />
      {/* Explicit properties only: transitioning font-size would lag the label while zooming. */}
      <span
        className={cn(
          'pointer-events-none absolute top-1/2 left-full whitespace-nowrap leading-none motion-safe:transition-[opacity,color] motion-safe:duration-150 motion-safe:ease-out',
          file.highlighted ? 'text-foreground' : 'text-muted-foreground',
        )}
        // Like Obsidian's canvas labels, the text keeps its 11px screen size.
        // Font size instead of a scale(1/zoom) transform: WebKitGTK blurs text
        // rasterised at 11px and then scaled by the viewport.
        style={{
          opacity: labelOpacity,
          marginLeft: 6 / zoom,
          fontSize: 11 / zoom,
          transform: 'translateY(-50%)',
        }}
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
  const [hoveredLink, setHoveredLink] = useState<string | null>(null)
  const [focusedLink, setFocusedLink] = useState<string | null>(null)
  const [selectedLink, setSelectedLink] = useState<string | null>(null)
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
    setHoveredLink(null)
    setFocusedLink(null)
    setSelectedLink(null)
    void invoke<ProjectGraphData>('project_graph', { projectId })
      .then((result) => { if (active) setGraph(result) })
      .catch((cause) => { if (active) setError(String(cause)) })
    return () => { active = false }
  }, [open, projectId])

  const [nodes, setNodes, onNodesChange] = useNodesState<GraphNode>([])
  const links = useMemo(() => dedupeLinks(graph?.edges ?? []), [graph])
  const layout = useMemo(() => (graph ? buildLayout(graph, projectId, links) : null), [graph, links, projectId])
  const flowRef = useRef<ReactFlowInstance<GraphNode, Edge> | null>(null)
  const dragRef = useRef<{ id: string; x: number; y: number; px: number; py: number } | null>(null)
  useEffect(() => { if (layout) setNodes(layout.nodes) }, [layout, setNodes])

  const hoverRef = useRef<{ hovered: string | null; neighbors: Set<string> }>({ hovered: null, neighbors: new Set() })

  const neighbors = useMemo(() => {
    const found = new Set<string>()
    if (!hovered) return found
    found.add(hovered)
    for (const link of links) {
      if (link.source === hovered) found.add(link.target)
      if (link.target === hovered) found.add(link.source)
    }
    return found
  }, [hovered, links])

  useEffect(() => {
    hoverRef.current = { hovered, neighbors }
    setNodes((current) => current.map((node) => ({
      ...node,
      data: {
        ...node.data,
        highlighted: node.id === hovered,
        near: hovered !== null && node.id !== hovered && neighbors.has(node.id),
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
        position: { x: Math.round(simNode.x ?? 0), y: Math.round(simNode.y ?? 0) },
        data: {
          ...node.data,
          highlighted: node.id === active,
          near: active !== null && node.id !== active && near.has(node.id),
          dimmed: active !== null && !near.has(node.id),
        },
      }
    }))
    sim.on('tick', onTick)
    sim.restart()
    return () => {
      sim.stop()
      sim.on('tick', null)
    }
  }, [open, layout, setNodes])

  const edges = useMemo<Edge[]>(() => links.map((link, index) => {
    const id = `link-${index}`
    const isSelected = selectedLink === id
    const isHovered = hoveredLink === id
    const isFocused = focusedLink === id
    const active = hovered !== null && (link.source === hovered || link.target === hovered)
    // Hovered, focused and selected links stay visible while a node hover dims the rest.
    const faded = hovered !== null && !active && !isHovered && !isFocused && !isSelected
    const strong = active || isHovered || isFocused || isSelected
    return {
      id,
      source: link.source,
      target: link.target,
      type: 'straight',
      selected: isSelected,
      style: {
        stroke: strong ? 'var(--primary)' : 'var(--muted-foreground)',
        strokeWidth: isSelected ? 2 : strong ? 1.5 : 1,
        opacity: faded ? 0.2 : strong ? 0.9 : 0.35,
        // Keep the hairline 1px at every zoom instead of thinning to subpixels.
        vectorEffect: 'non-scaling-stroke',
        transition: 'opacity 150ms ease-out, stroke 150ms ease-out, stroke-width 150ms ease-out',
      },
    }
  }), [links, hovered, hoveredLink, focusedLink, selectedLink])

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
    sim.alpha(0.2).alphaTarget(0.15).restart()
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
    // Drop the hover focus so the settle is not left dimmed.
    setHovered(null)
  }

  const selected = selectedLink === null ? undefined : links.find((_, index) => `link-${index}` === selectedLink)

  // Edges are focusable; React Flow's own Enter handling only talks to its
  // internal store, so pick the focused edge up here.
  const onGraphKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Enter' && event.key !== ' ') return
    const id = (event.target as Element).closest('.react-flow__edge')?.getAttribute('data-id')
    if (!id) return
    event.preventDefault()
    setSelectedLink(id)
  }

  // Inline edge styles win over React Flow's :focus rule, so mirror focus in
  // state to keep keyboard focus visible.
  const onGraphFocus = (event: FocusEvent<HTMLDivElement>) => {
    setFocusedLink((event.target as Element).closest('.react-flow__edge')?.getAttribute('data-id') ?? null)
  }
  const onGraphBlur = (event: FocusEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setFocusedLink(null)
  }

  return (
    <>
      <Button variant="outline" size="sm" onClick={() => setOpen(true)}><NetworkIcon /> Link graph</Button>
      <Dialog open={open} onOpenChange={(next) => { setOpen(next); if (!next) setFullscreen(false) }}>
        <DialogContent
          blurred={false}
          className={cn(
            'max-w-5xl sm:max-w-5xl',
            expanded && 'flex h-[calc(100dvh-1rem)] w-[calc(100vw-1rem)] max-w-none flex-col sm:max-w-none',
          )}
        >
          <DialogHeader className="flex-row items-center justify-between gap-2 pr-12">
            <DialogTitle>Link graph</DialogTitle>
            {!ui.narrow && links.length > 0 && (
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
              : links.length === 0
                ? <p className="text-sm text-muted-foreground">No [[wiki links]] between indexed Markdown files yet.</p>
                : ui.narrow ? (
                  <ul className="space-y-1 text-xs">
                    {links.map((link, index) => (
                      <li key={index} className="flex items-center gap-1">
                        <Button variant="ghost" size="sm" onClick={() => openFilePreview(projectId, link.source)}>{link.source}</Button>
                        <span className="text-muted-foreground">{link.mutual ? '↔' : '→'}</span>
                        <Button variant="ghost" size="sm" onClick={() => openFilePreview(projectId, link.target)}>{link.target}</Button>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <div
                    className={cn('relative rounded-md border', expanded ? 'min-h-0 flex-1' : 'h-[60vh]')}
                    onKeyDown={onGraphKeyDown}
                    onFocusCapture={onGraphFocus}
                    onBlurCapture={onGraphBlur}
                  >
                    {selected && (
                      <div
                        role="status"
                        className="pointer-events-none absolute top-2 left-2 z-10 max-w-[calc(100%-1rem)] truncate rounded-md border bg-card/90 px-2 py-1 text-xs text-card-foreground shadow-sm motion-safe:animate-in motion-safe:fade-in-0 motion-safe:zoom-in-95 motion-safe:duration-100"
                      >
                        {selected.source} <span className="text-muted-foreground">{selected.mutual ? '↔' : '→'}</span> {selected.target}
                      </div>
                    )}
                    {nodes.length === 0 ? (
                      <p className="p-4 text-sm text-muted-foreground">Loading…</p>
                    ) : (
                      <ReactFlow
                        key={expanded ? 'fullscreen' : 'windowed'}
                        className="motion-safe:animate-in motion-safe:fade-in-0 motion-safe:duration-150"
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
                        onEdgeMouseEnter={(_, edge) => setHoveredLink(edge.id)}
                        onEdgeMouseLeave={() => setHoveredLink(null)}
                        onEdgeClick={(_, edge) => setSelectedLink(edge.id)}
                        onPaneClick={() => setSelectedLink(null)}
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
