import assert from 'node:assert/strict'
import { test } from 'node:test'
import { setTimeout as wait } from 'node:timers/promises'
import { COLOURS } from '../src/terminal/colours.js'
import { shellOf } from '../src/terminal/shell.js'
import { readFileSync } from 'node:fs'

/** An xterm that draws when it is told to, and a host that writes down what it hears. */
function made(answer = {}) {
  const calls = []
  const drawing = []
  const term = {
    cols: 80, rows: 24, options: {}, text: '',
    write: (part, done) => drawing.push(() => ((term.text += Buffer.from(part)), done())),
    resize: (cols, rows) => (Object.assign(term, { cols, rows }), calls.push(`size ${cols}x${rows}`), term.sized({ cols, rows })),
    reset: () => (term.text = ''),
    onData: (run) => (term.type = run),
    onResize: (run) => (term.sized = run),
  }
  const draw = () => drawing.splice(0).forEach((run) => run())
  const host = {
    openTerminal: async (at, hear) => {
      Object.assign(host, hear)
      calls.push(`open ${at.folder} ${at.shell} ${at.columns}x${at.rows}`)
      host.before?.()
      await wait(1)
      if (answer instanceof Error) throw answer
      return { shell: 'cmd', name: 'cmd', from: 0, until: 0, again: false, build: 26300, columns: 80, rows: 24, ...answer }
    },
    typeInto: async (_, text) => (await wait(1), calls.push(`type ${text}`)),
    resizeTerminal: async (_, cols, rows) => calls.push(`pty ${cols}x${rows}`),
    seenOf: async (_, bytes) => calls.push(`seen ${bytes}`),
    closeTerminal: async () => calls.push('close'),
  }
  let ready = 0
  const shell = shellOf(term, 'a', host, () => ready++)
  return { term, host, shell, state: shell.state, calls, draw, ready: () => ready }
}
const bytes = (text) => new Uint8Array(Buffer.from(text))
const at = { folder: 'C:/work', shell: '' }

test('a new shell can be used at once, and typing keeps its order', { timeout: 60_000 }, async () => {
  const { term, state, shell, calls, ready } = made()
  term.type('lost')
  await shell.start(at)
  assert.deepEqual([state.stage, state.name, ready()], ['ready', 'cmd', 1])
  assert.equal(term.options.windowsPty.buildNumber, 26300)
  for (const letter of 'dir\r') term.type(letter)
  while (calls.length < 3) await wait(1)
  assert.deepEqual(calls, ['open C:/work  80x24', 'type d', 'type ir\r'])
})

test('a page that loads again draws the old output in its old size, and answers no old questions', async () => {
  const { term, host, state, shell, calls, draw, ready } = made({ again: true, from: 5, until: 8, columns: 100, rows: 30 })
  // Faster than the answer.
  host.before = () => (host.bytes(bytes('one')), host.state({ busy: true }))
  await shell.start(at)
  assert.deepEqual([state.stage, state.busy, ready()], ['starting', true, 0])
  term.type('\x1b[?1;2c')
  draw()
  assert.deepEqual([term.text, state.stage, ready()], ['one', 'ready', 1])
  term.resize(90, 20)
  await wait(5)
  assert.deepEqual(calls, ['open C:/work  80x24', 'size 100x30', 'size 90x20', 'pty 90x20'])
})

test('tells how far the screen is, and when the last words are drawn, the end', async () => {
  const { term, host, state, shell, calls, draw } = made()
  await shell.start(at)
  host.bytes(new Uint8Array(40_000))
  host.bytes(new Uint8Array(40_000))
  host.state({ ended: 3, at: 80_003 })
  draw()
  assert.equal(state.ended, null)
  host.bytes(bytes('bye'))
  draw()
  assert.equal(state.ended, 3)
  term.type('x')
  await wait(5)
  assert.deepEqual(calls.slice(1), ['seen 80000'])
})

test('a new start hears nothing of the one before', async () => {
  const { term, host, state, shell, calls, draw } = made()
  await shell.start(at)
  const old = { ...host }
  const again = shell.again(at)
  // At once, so that the page holds back what is typed now.
  assert.equal(state.stage, 'starting')
  await again
  old.bytes(bytes('old'))
  old.state({ ended: 1, at: 0 })
  host.bytes(bytes('new'))
  draw()
  assert.deepEqual([term.text, state.ended, state.stage], ['new', null, 'ready'])
  assert.deepEqual(calls.slice(1), ['close', 'open C:/work  80x24'])
  shell.leave()
  host.bytes(bytes('gone'))
  draw()
  assert.equal(term.text, 'new')
})

test('says why there is no shell', async () => {
  const { state, shell } = made(Error('no'))
  await shell.start(at)
  assert.deepEqual([state.stage, state.why], ['failed', 'no'])
})

// WCAG 2.2, 1.4.3
function contrast(a, b) {
  const [low, high] = [a, b].map((hex) => {
    const [red, green, blue] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue
  }).sort((x, y) => x - y)
  return (high + 0.05) / (low + 0.05)
}

test('the colours of programs are readable in light and dark', () => {
  const { color } = JSON.parse(readFileSync(new URL('../design/tokens.json', import.meta.url), 'utf8'))
  const grounds = { light: ['white', 'brightWhite'], dark: ['black'] }
  for (const [n, mode] of ['light', 'dark'].entries()) {
    assert.equal(Object.keys(COLOURS[mode]).length, 16)
    for (const [name, value] of Object.entries(COLOURS[mode])) {
      const other = grounds[mode].includes(name) ? color.text[n] : color.canvas[n]
      assert.ok(contrast(value, other) >= 4.5, `${name}, ${mode}: ${contrast(value, other).toFixed(2)}`)
    }
  }
})
