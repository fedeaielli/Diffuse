// Stable graph colours: folders take palette slots in path order, loose files
// hash their name. Six tokens, defined in index.css per theme.
export const GRAPH_COLORS = 6

export function graphHash(value: string): number {
  let hash = 0
  for (let index = 0; index < value.length; index++) {
    hash = (hash * 31 + value.charCodeAt(index)) | 0
  }
  return Math.abs(hash)
}

export function graphPalette(relPaths: string[]): Map<string, string> {
  const folders = [...new Set(
    relPaths.filter((path) => path.includes('/')).map((path) => path.slice(0, path.indexOf('/'))),
  )].sort()
  const folderIndex = new Map(folders.map((folder, index) => [folder, index]))
  const colors = new Map<string, string>()
  for (const path of relPaths) {
    const slash = path.indexOf('/')
    const slot = slash === -1
      ? graphHash(path) % GRAPH_COLORS
      : (folderIndex.get(path.slice(0, slash)) ?? 0) % GRAPH_COLORS
    colors.set(path, `var(--graph-${slot + 1})`)
  }
  return colors
}
