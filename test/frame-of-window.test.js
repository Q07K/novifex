import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { titleBar } from '../src/layout/title-bar.js'

const read = (path) => readFile(new URL(`../${path}`, import.meta.url), 'utf8')
const number = (text, sign) => Number(sign.exec(text)[1])

test('what Windows takes for the buttons lies where the page draws them', async () => {
  const [rust, buttons, bar, layout, marks] = await Promise.all(['src-tauri/src/frame/win32.rs', 'src/layout/WindowButtons.vue', 'src/layout/TabBar.vue', 'src/layout/layout.js', 'src/layout/window-marks.js'].map(read))
  const width = number(rust, /WIDTH: f64 = (\d+)/)
  const height = number(rust, /HEIGHT: f64 = (\d+)/)
  const css = /\nbutton \{([^}]*)\}/.exec(buttons)[1]
  assert.deepEqual([number(css, /width: (\d+)px/), number(css, /height: (\d+)px/)], [width, height])
  assert.equal(number(layout, /BAR = (\d+)/), height)
  assert.equal(number(bar, /\.last \{\s*padding-inline-end: (\d+)px/), width * 3)
  // From left to right in both.
  assert.deepEqual([...marks.matchAll(/act: '(\w+)'/g)].map((m) => m[1]), ['minimize', 'maximize', 'close'])
  assert.match(rust, /\[HTMINBUTTON, HTMAXBUTTON, HTCLOSE\]/)
})

test('a tap on the title bar does not leave the window hanging on the mouse', () => {
  const press = { detail: 1, buttons: 1 }
  const told = (waits, does) => {
    const acts = []
    does(titleBar((act) => acts.push(act), waits))
    return acts
  }
  const tap = (bar) => (bar.down(press), bar.up(), bar.move({ buttons: 0 }), bar.move(press))
  // The button came up where the page could not see it.
  const lost = (bar) => (bar.down(press), bar.move({ buttons: 0 }), bar.move(press))
  const pull = (bar) => (bar.down(press), bar.move(press), bar.move(press))
  const twice = (bar) => (bar.down({ ...press, detail: 2 }), bar.move(press))
  assert.deepEqual([tap, lost, pull, twice].map((does) => told(true, does)), [[], [], ['drag'], ['maximize']])
  assert.deepEqual([tap, lost, pull, twice].map((does) => told(false, does)), [['drag'], ['drag'], ['drag'], ['maximize']])
})
