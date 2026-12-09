// The backend stores directed wiki links. The graph has no arrows, so a
// reciprocal pair is one line and one spring; `mutual` drives the ↔ label.
export interface GraphLink {
  source: string
  target: string
  mutual: boolean
}

export function dedupeLinks(edges: { source: string; target: string }[]): GraphLink[] {
  const seen = new Map<string, GraphLink>()
  for (const edge of edges) {
    const key = edge.source < edge.target
      ? `${edge.source}\u0000${edge.target}`
      : `${edge.target}\u0000${edge.source}`
    const found = seen.get(key)
    if (!found) {
      seen.set(key, { source: edge.source, target: edge.target, mutual: false })
    } else if (found.source !== edge.source || found.target !== edge.target) {
      found.mutual = true
    }
  }
  return [...seen.values()]
}
