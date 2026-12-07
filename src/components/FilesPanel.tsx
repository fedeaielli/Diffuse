import { useStore } from '@/stores/reactive'
import { getActiveProject, projects, startIndex } from '@/stores/projects'
import { ProjectTree } from '@/components/ProjectTree'
import { Button } from '@/components/ui/button'
import { RefreshCwIcon } from 'lucide-react'

export function FilesPanel() {
  useStore(projects)
  const project = getActiveProject()
  const files = project ? projects.files[project.id] ?? [] : []

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-8 items-center gap-2 border-b px-3 text-xs font-medium">
        Files
        {project && <Button variant="ghost" size="icon-sm" className="ml-auto size-6" aria-label="Reindex" onClick={() => void startIndex(project.id)}><RefreshCwIcon /></Button>}
      </div>
      <div className="min-h-0 flex-1">
        {project ? (
          <ProjectTree files={files} projectId={project.id} />
        ) : (
          <p className="p-3 text-xs text-muted-foreground">Select a project to see its files.</p>
        )}
      </div>
    </div>
  )
}
