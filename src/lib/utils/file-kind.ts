// Diffuse file kinds. v1 indexes text, Markdown, code and PDF only.
export type FileKind = 'text' | 'markdown' | 'code' | 'pdf'

const MARKDOWN = new Set(['md', 'markdown', 'mdown', 'mkd'])
const PDF = new Set(['pdf'])
const CODE = new Set([
  'c', 'h', 'cc', 'cpp', 'cxx', 'hh', 'hpp', 'hxx', 'css', 'go', 'html', 'htm',
  'java', 'js', 'jsx', 'mjs', 'cjs', 'json', 'jsonc', 'py', 'rs', 'sh', 'bash',
  'zsh', 'sql', 'svelte', 'toml', 'ts', 'tsx', 'vue', 'xml', 'yaml', 'yml',
])

function ext(path: string) {
  const dot = path.lastIndexOf('.')
  return dot === -1 ? '' : path.slice(dot + 1).toLowerCase()
}

export function fileKind(path: string): FileKind {
  const e = ext(path)
  if (MARKDOWN.has(e)) return 'markdown'
  if (PDF.has(e)) return 'pdf'
  if (CODE.has(e)) return 'code'
  return 'text'
}

export function isIndexable(path: string): boolean {
  return fileKind(path) !== 'text' || !path.startsWith('.')
}
