import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { CopyIcon, SearchIcon } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { pushToast } from '@/stores/toasts'

interface LogFile { name: string; bytes: number; modified: number }

export function LogsSection() {
  const [files, setFiles] = useState<LogFile[]>([])
  const [selected, setSelected] = useState('')
  const [text, setText] = useState('')
  const [query, setQuery] = useState('')

  useEffect(() => {
    void invoke<LogFile[]>('logs_list').then((list) => {
      setFiles(list)
      setSelected((current) => current || list[0]?.name || '')
    }).catch(() => {})
  }, [])

  useEffect(() => {
    if (!selected) return
    void invoke<string>('logs_read', { name: selected, lines: 500 }).then(setText).catch(() => setText(''))
  }, [selected])

  const filtered = query ? text.split('\n').filter((line) => line.toLowerCase().includes(query.toLowerCase())).join('\n') : text
  const redacted = filtered.replace(/sk-[A-Za-z0-9_-]+/g, 'sk-***').replace(/Bearer\s+\S+/gi, 'Bearer ***')

  return (
    <>
      <div className="space-y-3">
      <div className="flex flex-wrap gap-2">
        <Select value={selected} onValueChange={(value) => { if (value) setSelected(value) }}>
          <SelectTrigger className="w-64"><SelectValue placeholder="Current session" /></SelectTrigger>
          <SelectContent>{files.map((file) => <SelectItem key={file.name} value={file.name}>{file.name}</SelectItem>)}</SelectContent>
        </Select>
        <label className="relative flex-1">
          <SearchIcon className="absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input value={query} placeholder="Filter text" className="pl-7" onChange={(event) => setQuery(event.target.value)} />
        </label>
        <Button variant="outline" size="icon" aria-label="Copy logs"
          onClick={() => void navigator.clipboard.writeText(redacted).then(() => pushToast('Logs copied.', 'success', 'app'))}><CopyIcon /></Button>
      </div>
      <p className="text-xs text-muted-foreground">Keys and file contents are never logged.</p>
      </div>
      <div className="min-w-0">
      {text ? <pre className="max-h-[50vh] overflow-auto rounded-md border bg-muted/20 p-3 text-xs leading-relaxed">{redacted || 'No line matches the filter.'}</pre>
        : <div className="space-y-2"><Skeleton className="h-4 w-3/4" /><Skeleton className="h-4 w-1/2" /></div>}
      </div>
    </>
  )
}
