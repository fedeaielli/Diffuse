export interface Project {
  id: number
  name: string
  path: string
  status: 'idle' | 'indexing' | 'paused' | 'error'
}

export const projects = $state({
  items: [] as Project[],
  activeId: null as number | null,
})

export function getActiveProject(): Project | null {
  return projects.items.find((project) => project.id === projects.activeId) ?? null
}
