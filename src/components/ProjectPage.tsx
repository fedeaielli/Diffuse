import { useEffect, useState } from 'react'
import { ArrowRightIcon, RefreshCwIcon } from 'lucide-react'
import { useStore } from '@/stores/reactive'
import { projectById, projects, loadFiles, startIndex } from '@/stores/projects'
import { chats, projectChats, selectChat, createChat, sendQuestion } from '@/stores/chats'
import { indexState } from '@/stores/index'
import { ProjectTree } from '@/components/ProjectTree'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Badge } from '@/components/ui/badge'
import { Progress } from '@/components/ui/progress'
import { ScrollArea } from '@/components/ui/scroll-area'
import { ProjectGraphButton } from '@/components/ProjectGraph'

export function ProjectPage({ projectId }: { projectId: number }) {
  useStore(projects)
  useStore(chats)
  useStore(indexState)
  const [prompt, setPrompt] = useState('')
  const project = projectById(projectId)
  const files = projects.files[projectId] ?? []
  const projectChatList = projectChats(projectId)
  useEffect(() => { if (!projects.files[projectId]) void loadFiles(projectId) }, [projectId])

  return (
    <section className="h-full">
      <ScrollArea className="h-full">
      <div className="mx-auto max-w-3xl space-y-6 p-6">
        <header className="space-y-1">
          <h1 className="text-xl font-semibold">{project?.name ?? 'Project'}</h1>
          <p className="truncate text-xs text-muted-foreground" title={project?.path}>{project?.path}</p>
        </header>
        <div className="flex flex-wrap items-center gap-2">
          <Badge variant="outline">{indexState.status}</Badge>
          <Badge variant="outline">{files.filter((file) => file.status === 'indexed').length} indexed files</Badge>
          <Button variant="outline" size="sm" onClick={() => void startIndex(projectId)}><RefreshCwIcon /> Reindex</Button>
          <ProjectGraphButton projectId={projectId} />
        </div>
        {indexState.status === 'indexing' && indexState.projectId === projectId && (
          <Progress value={indexState.total ? Math.round((indexState.done / indexState.total) * 100) : 0} />
        )}
        <div className="flex gap-2">
          <Input value={prompt} placeholder={`Ask about ${project?.name ?? 'this project'}…`}
            onChange={(event) => setPrompt(event.target.value)}
            onKeyDown={(event) => { if (event.key === 'Enter' && prompt.trim()) { void sendQuestion(prompt, [], projectId); setPrompt('') } }} />
          <Button onClick={() => { if (prompt.trim()) { void sendQuestion(prompt, [], projectId); setPrompt('') } }}><ArrowRightIcon /></Button>
        </div>
        <section>
          <h2 className="mb-2 text-sm font-medium">Recent chats</h2>
          <div className="space-y-1">
            {projectChatList.map((chat) => (
              <Button key={chat.id} variant="ghost" size="sm" className="w-full justify-start" onClick={() => void selectChat(chat.id)}>{chat.title}</Button>
            ))}
            <Button variant="outline" size="sm" onClick={() => void createChat(projectId)}>New chat in this project</Button>
          </div>
        </section>
        <section>
          <h2 className="mb-2 text-sm font-medium">Files</h2>
          <div className="max-h-96 overflow-hidden rounded-md border">
            <ProjectTree files={files} projectId={projectId} />
          </div>
        </section>
      </div>
      </ScrollArea>
    </section>
  )
}
