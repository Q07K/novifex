import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { COLOURS } from '../src/context/colours.js'

const css = readFileSync(new URL('../src/tokens.css', import.meta.url), 'utf8')
const MODES = ['light', 'dark']
/** The grounds of a bar and of the squares in the rows: a pane, a list, the short view above the message box, and what is still free in the bar. */
const grounds = ['canvas', 'surface', 'raised', 'inset'].map((name) => new RegExp(`--color-${name}: light-dark\\((#\\w+), (#\\w+)\\)`).exec(css).slice(1))
const HUES = ['instructions', 'yours', 'model', 'files', 'commands', 'work']

const linear = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
const light = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b
function contrast(a, b) {
  const [low, high] = [a, b].map((hex) => light(linear(hex))).sort((x, y) => x - y)
  return (high + 0.05) / (low + 0.05)
}

/** How an eye without one kind of cones sees it (Machado and others, 2009). */
const EYES = {
  all: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
  'no red cones': [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  'no green cones': [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
}
const seen = (rgb, eye) => EYES[eye].map((row) => Math.min(1, Math.max(0, row.reduce((sum, part, i) => sum + part * rgb[i], 0))))
function oklab([r, g, b]) {
  const [l, m, s] = [0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b, 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b, 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b].map(Math.cbrt)
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s]
}
const apart = (a, b, eye) => {
  const [x, y] = [a, b].map((hex) => oklab(seen(linear(hex), eye)))
  return 100 * Math.hypot(...x.map((value, i) => value - y[i]))
}

test('every colour stands out from the ground', () => {
  for (const [n, mode] of MODES.entries()) {
    for (const [name, pair] of Object.entries(COLOURS)) {
      for (const ground of grounds) assert.ok(contrast(pair[n], ground[n]) >= 3, `${mode}: ${name} on ${ground[n]} is ${contrast(pair[n], ground[n]).toFixed(2)}`)
    }
  }
})

test('any two colours can be told apart, also without red or green cones', () => {
  for (const [n, mode] of MODES.entries()) {
    for (const [i, a] of HUES.entries()) {
      for (const b of HUES.slice(0, i)) {
        for (const eye of Object.keys(EYES)) {
          const far = apart(COLOURS[a][n], COLOURS[b][n], eye)
          assert.ok(far >= (eye === 'all' ? 15 : 8), `${mode}, ${eye}: ${a} and ${b} are ${far.toFixed(1)} apart`)
        }
      }
    }
    // The two greys differ in how light they are.
    assert.ok(apart(COLOURS.small[n], COLOURS.rest[n], 'all') >= 10, `${mode}: the greys`)
  }
})
