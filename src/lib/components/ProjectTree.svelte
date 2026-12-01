<script lang="ts">
  import Icon from './Icon.svelte'
  import type { FileEntry } from '../stores/projects.svelte'
  import { openFilePreview } from '../stores/ui.svelte'

  let { files, projectId }: { files: FileEntry[]; projectId: number } = $props()

  interface Node {
    name: string
    path: string
    dir: boolean
    children: Node[]
    file?: FileEntry
  }

  let expanded = $state<string[]>([])

  interface Row {
    depth: number
    node: Node
  }

  function build(list: FileEntry[]): Node[] {
    const root: Node = { name: '', path: '', dir: true, children: [] }
    const byPath = new Map<string, Node>([['', root]])
    for (const file of list) {
      const parts = file.relPath.split('/')
      let node = root
      parts.forEach((part, index) => {
        const path = parts.slice(0, index + 1).join('/')
        let next = byPath.get(path)
        if (!next) {
          next = { name: part, path, dir: index < parts.length - 1, children: [] }
          byPath.set(path, next)
          node.children.push(next)
        }
        if (index === parts.length - 1) next.file = file
        node = next
      })
    }
    const sort = (nodes: Node[]) => {
      nodes.sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1))
      for (const node of nodes) sort(node.children)
    }
    sort(root.children)
    return root.children
  }

  const rows = $derived.by(() => {
    const out: Row[] = []
    const walk = (nodes: Node[], depth: number) => {
      for (const node of nodes) {
        out.push({ depth, node })
        if (node.dir && expanded.includes(node.path)) walk(node.children, depth + 1)
      }
    }
    walk(build(files), 0)
    return out
  })

  function toggle(path: string) {
    expanded = expanded.includes(path)
      ? expanded.filter((item) => item !== path)
      : [...expanded, path]
  }

  const STATUS: Record<FileEntry['status'], string> = {
    indexed: 'indexed',
    no_text: 'no extractable text',
    skipped: 'skipped',
    error: 'error',
  }
</script>

<ul class="tree" role="tree">
  {#each rows as row (row.node.path)}
    <li
      role="treeitem"
      aria-selected={false}
      aria-expanded={row.node.dir ? expanded.includes(row.node.path) : undefined}
    >
      <button
        type="button"
        class="row"
        class:dir={row.node.dir}
        class:root={row.depth === 0}
        style:--depth={row.depth}
        style:padding-left="{row.depth * 12 + 4}px"
        title={row.node.dir
          ? row.node.path
          : `${row.node.path} · ${STATUS[row.node.file?.status ?? 'skipped']}${row.node.file?.error ? `: ${row.node.file.error}` : ''}`}
        onclick={() =>
          row.node.dir ? toggle(row.node.path) : openFilePreview(projectId, row.node.path)}
      >
        {#if row.node.dir}
          <span class="chevron" class:closed={!expanded.includes(row.node.path)} aria-hidden="true">
            <Icon name="chevron-right" size={16} />
          </span>
        {/if}
        <Icon name={row.node.dir ? 'folder' : 'file-text'} size={16} />
        <span class="name">{row.node.name}</span>
        {#if !row.node.dir}
          <span
            class="dot {row.node.file?.status}"
            aria-label={STATUS[row.node.file?.status ?? 'skipped']}
          ></span>
        {/if}
      </button>
    </li>
  {/each}
</ul>

<style>
  .tree {
    margin: 0;
    padding: var(--sp-1) 0 var(--sp-1) var(--sp-3);
    list-style: none;
  }
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--sp-1);
    width: 100%;
    padding: 2px var(--sp-1);
    border: 0;
    border-radius: var(--r-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--fs-sm);
    text-align: left;
    cursor: pointer;
  }
  .row::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--depth) * 12px + 4px);
    border-left: 1px solid var(--divider);
  }
  .row.root::before {
    display: none;
  }
  .row.dir {
    font-weight: 500;
  }
  .row:not(.dir) {
    color: var(--muted);
  }
  .row:hover {
    background: var(--surface-2);
  }
  .row:focus-visible {
    outline: var(--focus-ring);
    outline-offset: -1px;
  }
  .chevron {
    display: grid;
    flex: 0 0 12px;
    place-items: center;
    width: 12px;
    height: 12px;
    transform: rotate(90deg);
    transition: transform var(--t-fast) var(--ease-out);
  }
  .chevron.closed {
    transform: rotate(0deg);
  }
  .chevron :global(svg) {
    width: 12px;
    height: 12px;
    stroke-width: 2.4;
  }
  @media (prefers-reduced-motion: reduce) {
    .chevron {
      transition: none;
    }
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .dot {
    flex: 0 0 6px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ok);
  }
  .dot.no_text,
  .dot.skipped {
    background: var(--disabled);
  }
  .dot.error {
    background: var(--err);
  }
</style>
