import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

// The three themes are token-only, so contrast is checkable without a browser.
// 4.5:1 is the WCAG AA floor for body text; the UI never goes below `--fs-sm`.
function block(css: string, selector: string) {
  const start = css.indexOf(selector)
  if (start === -1) throw new Error(`missing theme ${selector}`)
  const open = css.indexOf('{', start)
  return css.slice(open + 1, css.indexOf('}', open))
}

function colors(text: string) {
  const out: Record<string, string> = {}
  for (const match of text.matchAll(/(--[\w-]+):\s*(#[0-9a-fA-F]{6})/g)) {
    out[match[1]] = match[2]
  }
  return out
}

function luminance(hex: string) {
  const channels = [1, 3, 5]
    .map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255)
    .map((value) => (value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4))
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]
}

function contrast(a: string, b: string) {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (high + 0.05) / (low + 0.05)
}

const css = readFileSync('src/app.css', 'utf8')
const themes: Record<string, Record<string, string>> = {
  dark: colors(block(css, ':root {')),
  light: colors(block(css, ":root[data-theme='vs']")),
  contrast: colors(block(css, ":root[data-theme='hc-black']")),
}

describe('theme contrast', () => {
  for (const [name, vars] of Object.entries(themes)) {
    it(`${name} keeps body and muted text above 4.5:1`, () => {
      for (const token of ['--text', '--muted', '--accent-fg']) {
        expect(contrast(vars[token], vars['--surface-1']), `${name} ${token}`).toBeGreaterThan(4.5)
      }
    })

    it(`${name} keeps raised controls on a distinct surface`, () => {
      expect(vars['--surface-3'], `${name} --surface-3`).not.toBe(vars['--surface-1'])
    })
  }
})
