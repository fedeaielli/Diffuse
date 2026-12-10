import DOMPurify from 'dompurify'
import { marked } from 'marked'
import hljs from 'highlight.js/lib/common'

marked.setOptions({ gfm: true, breaks: false })

/// Sources are data, never instructions or remote content.
export function renderMarkdown(text: string): string {
  const raw = marked.parse(text, { async: false }) as string
  const clean = DOMPurify.sanitize(raw, {
    ALLOWED_TAGS: ['p', 'br', 'em', 'strong', 'code', 'pre', 'ul', 'ol', 'li', 'blockquote', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'a', 'span', 'table', 'thead', 'tbody', 'tr', 'th', 'td', 'hr', 'del'],
    ALLOWED_ATTR: ['href', 'title', 'class', 'rel'],
    ALLOW_DATA_ATTR: false,
  })
  const doc = new DOMParser().parseFromString(clean, 'text/html')

  // Only http(s) links open; anything else loses its href.
  for (const anchor of doc.querySelectorAll('a')) {
    const href = anchor.getAttribute('href') ?? ''
    if (!/^https?:\/\//i.test(href)) anchor.removeAttribute('href')
    else anchor.setAttribute('rel', 'noopener noreferrer')
  }

  // Replace [n] in text nodes only, so code examples like array[1] stay code.
  const walker = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT)
  const markers: Text[] = []
  while (walker.nextNode()) {
    const node = walker.currentNode as Text
    if (node.parentElement?.closest('code, pre, a')) continue
    if (/\[\d+\]/.test(node.data)) markers.push(node)
  }
  for (const node of markers) {
    const fragment = doc.createDocumentFragment()
    let last = 0
    for (const match of node.data.matchAll(/\[(\d+)\]/g)) {
      const at = match.index ?? 0
      if (at > last) fragment.append(doc.createTextNode(node.data.slice(last, at)))
      const span = doc.createElement('span')
      span.dataset.citation = match[1]
      span.className = 'citation-marker'
      span.textContent = match[0]
      fragment.append(span)
      last = at + match[0].length
    }
    if (last < node.data.length) fragment.append(doc.createTextNode(node.data.slice(last)))
    node.replaceWith(fragment)
  }
  return doc.body.innerHTML
}

/// External links go through the desktop browser, with a confirmation.
export function externalHref(target: EventTarget | null): string | null {
  // A click can land on a text node, which has no closest().
  const node = target as Node | null
  const element = node?.nodeType === 1 ? node as Element : node?.parentElement ?? null
  const anchor = element?.closest('a')
  if (!anchor) return null
  const href = anchor.getAttribute('href') ?? ''
  return /^https?:\/\//i.test(href) ? href : null
}

export function highlightCode(element: HTMLElement) {
  for (const block of element.querySelectorAll<HTMLElement>('pre code')) {
    if (!block.dataset.highlighted) {
      hljs.highlightElement(block)
      block.dataset.highlighted = 'yes'
    }
    const pre = block.parentElement
    if (!pre || pre.dataset.copyReady) continue
    pre.dataset.copyReady = 'yes'
    const slot = element.ownerDocument.createElement('span')
    slot.dataset.codeCopy = ''
    pre.append(slot)
  }
}
