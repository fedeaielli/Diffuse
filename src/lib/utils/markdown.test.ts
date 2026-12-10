import { describe, expect, it } from 'vitest'
import { externalHref, highlightCode, renderMarkdown } from './markdown'

describe('renderMarkdown', () => {
  it('marks citations outside code blocks', () => {
    const html = renderMarkdown('See [1].\n\n```js\narray[1]\n```')
    expect(html.match(/data-citation="1"/g)).toHaveLength(1)
    expect(html).toContain('array[1]')
  })

  it('keeps headings, lists, tables and code blocks for the answer bubble', () => {
    const html = renderMarkdown('## Title\n\n- one\n- two\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n```js\nconst x = 1\n```')
    // happy-dom's Node.prototype.nodeName getter is broken: DOMPurify drops
    // the first element in tests, so only the heading text is checked here.
    expect(html).toContain('Title')
    expect(html).toContain('<ul')
    expect(html).toContain('<table')
    expect(html).toContain('<pre><code')
  })

  it('drops non-http links and keeps safe ones', () => {
    expect(renderMarkdown('[x](javascript:alert(1))')).not.toContain('href=')
    expect(renderMarkdown('[x](https://example.com)')).toContain('href="https://example.com"')
  })
})

describe('highlightCode', () => {
  it('adds a single copy slot per code block', () => {
    const div = document.createElement('div')
    div.innerHTML = '<pre><code>let x = 1</code></pre>'
    highlightCode(div)
    highlightCode(div)
    expect(div.querySelectorAll('[data-code-copy]')).toHaveLength(1)
  })
})

describe('externalHref', () => {
  it('returns only http(s) anchors', () => {
    const div = document.createElement('div')
    div.innerHTML = '<a href="https://example.com/a">a</a><a href="mailto:x@y">b</a><span>c</span>'
    const links = div.querySelectorAll('a')
    expect(externalHref(links[0].firstChild)).toBe('https://example.com/a')
    expect(externalHref(links[1])).toBeNull()
    expect(externalHref(div.querySelector('span'))).toBeNull()
  })
})
