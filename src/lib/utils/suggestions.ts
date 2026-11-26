export interface SuggestableFile {
  relPath: string
  kind: string
  status: string
}

export const FALLBACK_SUGGESTIONS = [
  'What is in this project?',
  'How is the code organized?',
  'Where is deployment documented?',
]

const KIND_ORDER = ['markdown', 'pdf', 'code', 'text']

function prompt(file: SuggestableFile) {
  const name = file.relPath.split('/').at(-1) ?? file.relPath
  if (file.kind === 'pdf') return `What does ${name} cover?`
  if (file.kind === 'code') return `What does ${name} do?`
  return `What does ${name} contain?`
}

/// One file per kind first, so three code files do not become three clones.
export function suggestionsFor(files: SuggestableFile[]): string[] {
  const indexed = files.filter((file) => file.status === 'indexed')
  if (indexed.length === 0) return FALLBACK_SUGGESTIONS
  const prompts: string[] = []
  const add = (file: SuggestableFile) => {
    const text = prompt(file)
    if (prompts.length < 3 && !prompts.includes(text)) prompts.push(text)
  }
  for (const kind of KIND_ORDER) {
    const file = indexed.find((candidate) => candidate.kind === kind)
    if (file) add(file)
  }
  for (const file of indexed) add(file)
  return prompts.length ? prompts : FALLBACK_SUGGESTIONS
}
