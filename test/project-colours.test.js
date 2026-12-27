import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { COLOURS, TICK, tint } from '../src/projects/colours.js'

const css = readFileSync(new URL('../src/tokens.css', import.meta.url), 'utf8')
const token = (name) => new RegExp(`--color-${name}: light-dark\\((#\\w+), (#\\w+)\\)`).exec(css).slice(1)
const light = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)).reduce((sum, part, i) => sum + part * [0.2126, 0.7152, 0.0722][i], 0)
function contrast(a, b) {
  const [low, high] = [light(a), light(b)].sort((x, y) => x - y)
  return (high + 0.05) / (low + 0.05)
}
const dimmed = (hex) => '#' + [1, 3, 5].map((i) => Math.round(parseInt(hex.slice(i, i + 2), 16) * 0.9).toString(16).padStart(2, '0')).join('')
const holds = (what, least, over, ground) => {
  for (const [n, mode] of ['light', 'dark'].entries()) assert.ok(contrast(over[n], ground[n]) >= least, `${mode}: ${what} is ${contrast(over[n], ground[n]).toFixed(2)}`)
}

test('everything on the ground of a project can be read', () => {
  for (const [name, colour] of Object.entries(COLOURS)) {
    // Words of the bar, also the sizes of a change and the marks of a chat.
    for (const word of ['text', 'text-muted', 'success', 'warning', 'danger', 'info']) holds(`${word} on ${name}`, 4.5, token(word), colour.ground)
    // The numbers are dimmed then: `.changes:hover > .lines` in chat/Room.vue.
    for (const word of ['success', 'danger']) holds(`the size of a change on ${name}, under the mouse`, 4.5, token(word).map(dimmed), colour.hover)
    holds(`the edge of a field on ${name}`, 3, token('border-control'), colour.ground)
    for (const step of ['ground', 'hover', 'chosen', 'both']) {
      holds(`text on ${name} ${step}`, 4.5, token('text'), colour[step])
      holds(`the project on ${name} ${step}`, 4.5, colour.ink, colour[step])
      for (const tone of ['success', 'warning', 'danger', 'info']) holds(`the mark ${tone} on ${name} ${step}`, 3, token(tone), colour[step])
    }
  }
})

test('the name of a project can be read in the list, in the card of a tab and in a menu', () => {
  for (const [name, { ink }] of Object.entries(COLOURS)) for (const ground of ['canvas', 'surface', 'raised', 'active', 'selected']) holds(`${name} on ${ground}`, 4.5, ink, token(ground))
})

test('the buttons of the palette stand out, and so does the tick on them', () => {
  for (const [name, { dot, edge = dot, tick = TICK }] of Object.entries(COLOURS)) {
    for (const ground of ['canvas', 'raised']) holds(`${name} on ${ground}`, 3, edge, token(ground))
    holds(`the tick on ${name}`, 3, tick, dot)
  }
})

test('a colour that does not exist looks like none', () => {
  for (const wrong of [undefined, '', 'mauve', 'toString']) assert.deepEqual(tint(wrong), tint(''))
  assert.deepEqual(Object.keys(tint('blue')), Object.keys(tint('')))
  assert.equal(tint('blue')['--tint'], 'light-dark(#e0efff, #162330)')
})
