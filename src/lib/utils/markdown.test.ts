import { describe, expect, it } from 'vitest'
import { externalHref, renderMarkdown } from './markdown'

describe('renderMarkdown', () => {
  it('marks citations outside code blocks', () => {
    const html = renderMarkdown('See [1].\n\n```js\narray[1]\n```')
    expect(html.match(/data-citation="1"/g)).toHaveLength(1)
    expect(html).toContain('array[1]')
  })

  it('drops non-http links and keeps safe ones', () => {
    expect(renderMarkdown('[x](javascript:alert(1))')).not.toContain('href=')
    expect(renderMarkdown('[x](https://example.com)')).toContain('href="https://example.com"')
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
