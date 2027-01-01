import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { registerHooks } from 'node:module'
import { test } from 'node:test'

const stand = {
  'words.js': 'export const words = () => (name) => name',
  'host.js': 'export const hangs = true; export const leavingTake = async () => {}; export const leavingShow = async () => {}; export const leavingDo = async () => {}',
  'icons.js': 'export const [PanelLeft, Plus, X] = [{}, {}, {}]',
  'face.js': 'export const faceOf = () => ({})',
  'layout.js': 'export const BAR = 40; export const GAP = 6; export const seen = { value: new Map() }',
  'same.js': 'export const same = (a, b) => a === b',
  'travel.js': 'export const roomOf = () => ({ w: 900, h: 700 })',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const { placesIn } = await import('../src/layout/leaving.js')

test('the tabs stand in the picture where the new window will have them', () => {
  assert.deepEqual(placesIn(960, 1, 0), [{ x: 40, w: 232 }])
  assert.deepEqual(placesIn(1200, 2, 1), [{ x: 40, w: 232 }, { x: 278, w: 232 }])
  // They share what is there, up to the `+` and the buttons of the window.
  const four = placesIn(960, 4, 0)
  assert.equal(new Set(four.map(({ w }) => w)).size, 1)
  assert.equal(four.at(-1).x + four.at(-1).w, 960 - 204)
  // The shown one stays wide enough for its `×`.
  const many = placesIn(560, 6, 2)
  assert.deepEqual(many.map(({ w }) => w), [64, 64, 88, 64, 64, 64])
})

test('the sizes in the picture are those of the page and of the window', async () => {
  const [picture, travel, rust, bar, layout, pane] = await Promise.all(['src/layout/leaving.js', 'src/layout/travel.js', 'src-tauri/src/leaving.rs', 'src/layout/TabBar.vue', 'src/layout/Layout.vue', 'src/ui/Pane.vue'].map((path) => readFile(new URL(`../${path}`, import.meta.url), 'utf8')))
  const [, x, y] = /GRIP: \(f64, f64\) = \((\d+)\.0, (\d+)\.0\)/.exec(rust)
  assert.match(travel, new RegExp(`x: mouse\\.x - px\\(${x}\\), y: mouse\\.y - px\\(${y}\\)`))
  const [, top, high, , corner] = /TOP, HIGH, ROUND, CORNER, FOOT\] = \[(\d+), (\d+), (\d+), (\d+),/.exec(picture)
  assert.match(bar, new RegExp(`padding: var\\(--space-${top}\\) var\\(--space-12\\) 0;`))
  assert.match(bar, new RegExp(`height: ${high}px;`))
  assert.match(pane, new RegExp(`min-height: ${/HEAD = (\d+)/.exec(picture)[1] - 1}px;`))
  assert.match(layout, new RegExp(`border-radius: ${corner}px;`))
})
