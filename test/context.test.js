import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import { test } from 'node:test'
import { ORDER } from '../src/context/colours.js'
import { barOf, inOrder, partOf } from '../src/context/parts.js'

// The words follow the language in the settings, which come from the engine.
registerHooks({
  resolve: (name, context, next) => (name === './store.js' ? { url: `data:text/javascript,export const state = { settings: { values: { screen: { language: 'en' } } } }`, shortCircuit: true } : next(name, context)),
})
const { PARTS, PIECES, pieceName, shareOf } = await import('../src/context/texts.js')

const root = new URL('../src-tauri/', import.meta.url)
const source = (path) => readFileSync(new URL(path, root), 'utf8')
const full = {
  used: 10000, window: 32768, reserve: 8000, clears_at: 18576, sums_at: 21795,
  parts: [{ kind: 'files', tokens: 7000 }, { kind: 'said', tokens: 2000 }, { kind: 'guide', tokens: 1000 }],
}
const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a} is not ${b}`)

test('the ring says a whole percent, never more than all', () => {
  assert.equal(partOf(full), 31)
  assert.equal(partOf({ used: 40000, window: 32768 }), 100)
  assert.equal(partOf({ used: 0, window: 32768 }), 0)
  assert.equal(partOf({ used: 900, window: 0 }), null)
})

test('the bar has every part in its own place, the room for the reply at the end and the rest free', () => {
  const bar = barOf(full)
  assert.deepEqual(bar.parts.map(({ kind }) => kind), ['guide', 'said', 'files'])
  near(bar.parts[0].from, 0)
  for (const n of [1, 2]) near(bar.parts[n].from, bar.parts[n - 1].from + bar.parts[n - 1].size)
  near(bar.parts.reduce((all, { size }) => all + size, 0), (100 * 10000) / 32768)
  near(bar.reserve.from + bar.reserve.size, 100)
  near(bar.marks.clears, (100 * 18576) / 32768)
  assert.ok(bar.marks.clears < bar.marks.sums && bar.marks.sums <= bar.reserve.from)
  assert.equal(bar.free, 32768 - 10000 - 8000)
})

test('nothing stands outside of the bar when the context is nearly or more than full', () => {
  const nearly = barOf({ ...full, used: 30000, parts: [{ kind: 'files', tokens: 30000 }] })
  assert.deepEqual([nearly.reserve.tokens, nearly.free], [2768, 0])
  near(nearly.reserve.from, nearly.parts[0].size)
  const over = barOf({ ...full, used: 40000, parts: [{ kind: 'files', tokens: 40000 }] })
  near(over.parts[0].size, 100)
  assert.deepEqual([over.reserve.size, over.free], [0, 0])
})

test('without a known size, the parts fill the bar and nothing is marked', () => {
  const bar = barOf({ ...full, window: 0, reserve: 0, clears_at: 0, sums_at: 0 })
  near(bar.parts.reduce((all, { size }) => all + size, 0), 100)
  assert.deepEqual([bar.reserve.size, bar.free, bar.marks], [0, 0, { clears: null, sums: null }])
})

test('rows keep their places while somebody reads in one', () => {
  const parts = ['commands', 'files', 'said', 'mcp'].map((kind) => ({ kind }))
  const kinds = (rows) => rows.map(({ kind }) => kind).join()
  assert.equal(kinds(inOrder(parts, ['said', 'files', 'commands'], true)), 'said,files,commands,mcp')
  assert.equal(kinds(inOrder(parts, ['said', 'files', 'commands'], false)), 'commands,files,said,mcp')
})

test('every part that the engine knows has a place, a name and words what it is for', () => {
  const [, body] = /pub enum Purpose \{([^}]*)\}/.exec(source('wire/src/chat.rs'))
  const kinds = [...body.matchAll(/^ {4}(\w+),/gm)].map(([, name]) => name.toLowerCase()).sort()
  assert.ok(kinds.length > 15)
  assert.deepEqual([...ORDER].sort(), kinds)
  for (const texts of Object.values(PARTS)) {
    assert.deepEqual(Object.keys(texts).sort(), kinds)
    for (const [name, about] of Object.values(texts)) assert.ok(name && /[.]$/.test(about), name)
  }
})

test('every tool and every reminder has a name, and a made-up tool keeps its own', () => {
  const engine = globSync('engine/src/**/*.rs', { cwd: root }).map(source).join('\n')
  const tools = [...engine.matchAll(/ name: "(\w+)"\.into\(\),\s+description|Nudge::\w+ => "(\w+)"|Purpose::Reminders, "(\w+)"/gm)].map(([, tool, nudge, other]) => tool ?? nudge ?? other)
  assert.ok(tools.length > 20)
  for (const names of Object.values(PIECES)) assert.deepEqual(tools.filter((name) => !names[name]), [])
  assert.deepEqual(Object.keys(PIECES.en), Object.keys(PIECES.ko))
  assert.equal(pieceName('other', { name: 'constructor', count: 1, line: 3 }), 'constructor')
  assert.equal(pieceName('files', { name: 'read', count: 1, line: 3 }), 'Read')
  assert.notEqual(pieceName('skills', { name: 'skill', count: 3 }), pieceName('skills', { name: 'skill', count: 1, line: 3 }))
  assert.notEqual(pieceName('reminders', { name: 'todo', count: 1, line: 3 }), pieceName('tasks', { name: 'todo', count: 1, line: 3 }))
  assert.equal(pieceName('files', { name: '', count: 12 }), '12 smaller ones')
})

test('a share is short, and something small is never nothing', () => {
  assert.equal(shareOf(4915, 32768), '15%')
  assert.equal(shareOf(5000, 32768), '15.3%')
  assert.equal(shareOf(10, 32768), '<0.1%')
  assert.equal(shareOf(0, 32768), '0%')
  assert.equal(shareOf(10, 0), '')
})
