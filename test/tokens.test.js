import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { glob, readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { hashDesign, toCss, toTokens } from '../scripts/design.mjs'

const file = (path) => new URL(`../${path}`, import.meta.url)
const tokens = JSON.parse(await readFile(file('design/tokens.json'), 'utf8'))

test('the values and the CSS are made from the design file', async () => {
  assert.equal(tokens.design, await hashDesign(), 'design/novifex.fig changed: run "npm run design"')
  assert.equal(await readFile(file('src/tokens.css'), 'utf8'), toCss(tokens), 'run "npm run design"')
})

test('a variable the CSS cannot use is an error', () => {
  assert.throws(() => toTokens([['colour-text', '#000000']]), /Name the variable "colour-text"/)
  assert.throws(() => toTokens([['text-huge', 32]]), /Name the variable "text-huge"/)
  assert.throws(() => toTokens([['text-huge-size', 32]]), /"text-huge" needs/)
  assert.throws(() => toTokens([['font-heading', 'Arial']]), /Add "font-heading"/)
})

test('sizes sit on the 4px grid, and spacing may also be 2 or 6', () => {
  const { full, ...radius } = tokens.radius
  const lines = Object.values(tokens.text).map(({ line }) => line)
  for (const size of [radius, tokens.control, tokens.icon, tokens.layout, lines].flatMap(Object.values)) {
    assert.equal(size % 4, 0, `${size}px`)
  }
  for (const size of Object.values(tokens.space)) {
    assert.ok(size === 2 || size === 6 || size % 4 === 0, `${size}px`)
  }
})

test('the app only uses sizes that exist', async () => {
  for await (const path of glob('src/**/*.{vue,css}', { cwd: file('.') })) {
    for (const [use, group, name] of (await readFile(file(path), 'utf8')).matchAll(/var\(--(space|radius|control|icon|layout|border)-([a-z0-9]+)/g)) {
      assert.ok(Object.hasOwn(tokens[group], name), `${path}: ${use})`)
    }
  }
})

// WCAG 2.2: 4.5 for text (1.4.3), 3 for control edges and focus (1.4.11).
function contrast(a, b) {
  const [low, high] = [a, b]
    .map((hex) => {
      const [r, g, b] = [1, 3, 5]
        .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
        .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
      return 0.2126 * r + 0.7152 * g + 0.0722 * b
    })
    .sort((x, y) => x - y)
  return (high + 0.05) / (low + 0.05)
}

const plain = ['canvas', 'surface', 'inset', 'raised', 'hover', 'active', 'selected']
const status = ['info', 'success', 'warning', 'danger']
const tinted = [...status.map((name) => `${name}-subtle`), 'diff-add', 'diff-remove']
const pairs = [
  [4.5, ['text'], [...plain, ...tinted, 'diff-add-word', 'diff-remove-word', 'text-selection']],
  [4.5, ['text-muted'], [...plain, ...tinted]],
  [4.5, ['link', ...status], plain],
  ...status.map((name) => [4.5, [name], [`${name}-subtle`]]),
  [4.5, ['success'], ['diff-add']],
  [4.5, ['danger'], ['diff-remove']],
  [4.5, ['on-accent'], ['accent', 'accent-hover', 'accent-active']],
  [4.5, ['on-danger'], ['danger-solid', 'danger-solid-hover', 'danger-solid-active']],
  [3, ['border-control', 'focus', 'accent', 'danger-solid'], [...plain, ...tinted]],
]

test('colours are readable in light and dark', () => {
  for (const [least, fronts, backs] of pairs) {
    for (const front of fronts) {
      for (const back of backs) {
        for (const [i, mode] of ['light', 'dark'].entries()) {
          const ratio = contrast(tokens.color[front][i], tokens.color[back][i])
          assert.ok(ratio >= least, `${front} on ${back}, ${mode}: ${ratio.toFixed(2)}`)
        }
      }
    }
  }
})

test('the page takes its colours and sizes from the tokens', async () => {
  const css = await readFile(file('src/style.css'), 'utf8')
  assert.doesNotMatch(css, /#[0-9a-f]{3,8}\b|\b(rgb|hsl|oklch)a?\(/i, 'use var(--color-...)')
  for (const [, name] of css.matchAll(/var\((--[\w-]+)/g)) {
    assert.ok(toCss(tokens).includes(`  ${name}: `), `no token ${name}`)
  }
  for (const [size, px] of css.matchAll(/\b(\d+)px/g)) {
    assert.ok(px <= 2 || px % 4 === 0, `${size} is not on the 4px grid`)
  }
})

test('Pretendard is the unmodified 1.3.9 release', async () => {
  const font = await readFile(file('src/fonts/pretendard/PretendardVariable.woff2'))
  assert.equal(
    createHash('sha256').update(font).digest('hex'),
    '9599f12fd42fc0bce1cd50b47a0c022e108d7aa64dd0d1bb0ed44f3282d900b4',
  )
})
