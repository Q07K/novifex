import assert from 'node:assert/strict'
import { test } from 'node:test'
import { kindOf, ofTurn, turnsIn, withMade } from '../src/chat/made.js'
import { toRows, withDraft, withHelpers } from '../src/chat/rows.js'

let line = 0
const item = (what) => ({ line: ++line, at: line * 10, what })
const said = (text = 'x') => item({ said: { text } })
const call = (id, tool, values = {}) => ({ id, tool, title: tool, arguments: JSON.stringify(values) })
const replied = (text, calls = []) => item({ replied: { text, thinking: '', calls, spent: null } })
const answered = (id, ok = true) => item({ answered: { call: id, ok, text: 'x' } })
const short = (turns) => turns.map(({ files, pictures, last }) => ({ files, pictures, last }))

const first = () => [
  said(),
  replied('', [call(1, 'write', { path: 'brand-options.svg', content: '<svg/>' }), call(2, 'read', { path: 'a.js' }), call(3, 'edit', { path: 'b.js' })]), answered(1), answered(2), answered(3, false),
  replied('![브랜드 색](brand-options.svg)'),
]

test('a turn has the files that its tools wrote and the pictures that it shows', () => {
  assert.deepEqual(short(turnsIn(first(), false)), [{ files: ['brand-options.svg'], pictures: ['brand-options.svg'], last: true }])
  const two = [...first(), said(), replied('', [call(4, 'edit', { path: 'b.js' }), call(5, 'write', { path: 'b.js' })]), answered(4), answered(5), replied('Done.')]
  assert.deepEqual(short(turnsIn(two, false)), [
    { files: ['brand-options.svg'], pictures: ['brand-options.svg'], last: false },
    { files: ['b.js'], pictures: [], last: true },
  ])
})

test('a turn is over with its last reply, however the work went', () => {
  const work = [said(), replied('Now.', [call(1, 'write', { path: 'a.md' })]), answered(1)]
  assert.deepEqual(turnsIn(work, true), [], 'it still works')
  assert.deepEqual(short(turnsIn(work, false)), [{ files: ['a.md'], pictures: [], last: true }], 'the app was closed in the middle')
  // A word in between belongs to the same work.
  const more = [...work, said('and b'), replied('', [call(2, 'write', { path: 'b.md' })]), answered(2)]
  assert.deepEqual(turnsIn(more, true), [])
  assert.deepEqual(short(turnsIn([...more, replied('Done.')], false)), [{ files: ['a.md', 'b.md'], pictures: [], last: true }])
  // The turn before stays while the next one works.
  assert.deepEqual(short(turnsIn([...more, replied('Done.'), said(), replied('', [call(3, 'write', { path: 'c.md' })])], true)), [{ files: ['a.md', 'b.md'], pictures: [], last: false }])
  const stopped = [...work, item({ cut: { text: '', why: 'person' } })]
  assert.equal(turnsIn([...stopped, said(), replied('x')], false).length, 2)
  assert.deepEqual(short(turnsIn([...stopped, item('continued'), replied('', [call(4, 'write', { path: 'd.md' })]), answered(4), replied('Done.')], false)), [{ files: ['a.md', 'd.md'], pictures: [], last: true }])
  assert.deepEqual(turnsIn([], false), [])
})

test('a design that was changed is a file, one that was only opened is none', () => {
  const items = [said(), replied('', [call(1, 'canvas_open', { path: 'a.fig' }), call(2, 'canvas_look'), call(3, 'canvas_open', { path: 'b.fig' }), call(4, 'canvas_change', { steps: [] })]), answered(1), answered(2), answered(3), answered(4), replied('Done.')]
  assert.deepEqual(turnsIn(items, false)[0].files, ['b.fig'])
  assert.deepEqual(turnsIn([said(), replied('', [{ id: 1, tool: 'write', arguments: 'broken' }, call(2, 'write', { path: 3 })]), answered(1), answered(2)], false)[0].files, [])
})

test('what was made stands below the last reply of its turn', () => {
  const items = [...first(), said(), replied('Second')]
  const rows = toRows(items)
  const kinds = (all) => all.map(({ kind }) => kind)
  assert.deepEqual(kinds(withMade(rows, turnsIn(items, false))), ['said', 'work', 'reply', 'made', 'said', 'reply', 'made'])
  const live = withHelpers(withDraft(rows, { text: 'Third', thinking: '', tools: [] }, 3), [{ id: 'h', at: items.at(-1).at + 5 }])
  assert.deepEqual(kinds(withMade(live, turnsIn(items, true))), ['said', 'work', 'reply', 'made', 'said', 'reply', 'helper', 'reply'])
  assert.equal(new Set(withMade(rows, turnsIn(items, false)).map(({ key }) => key)).size, 7)
})

test('what commands wrote belongs to the turn in which it came', () => {
  const [old, fresh, copy] = [{ path: 'old.js', changed: 5 }, { path: 'fresh.js', changed: 21 }, { path: 'copy.png', changed: 1 }]
  const all = [old, fresh, copy]
  const paths = (files) => files.map(({ path }) => path)
  const [first, second] = turnsIn([...[said(), replied('x')].map((one, n) => ({ ...one, line: n + 1, at: n })), ...[said(), replied('x')].map((one, n) => ({ ...one, line: n + 3, at: n + 20 }))], false)
  assert.deepEqual(paths(ofTurn(all, first)), ['old.js', 'fresh.js', 'copy.png'], 'the engine only tells what changed since the chat began')
  assert.deepEqual(paths(ofTurn(all, second, ['old.js'])), ['fresh.js', 'copy.png'], 'a copy keeps the time of its original')
  assert.deepEqual(paths(ofTurn(all, second)), ['fresh.js'], 'nobody looked at the end of the turn before')
  // The person goes on with the files after the turn.
  const later = [{ ...old, changed: 900 }, { ...fresh, changed: 900 }]
  for (const before of [undefined, ['old.js', 'fresh.js']]) assert.deepEqual(paths(ofTurn(later, second, before)), [])
  assert.deepEqual(paths(ofTurn(later, second, ['old.js'], ['fresh.js'])), ['fresh.js'], 'it was made in this turn')
})

test('files that can be looked at are cards', () => {
  assert.deepEqual(['a.PNG', 'a.svg', 'x/a.html', 'a.fig', 'README.md', 'a.js', 'png', 'Makefile'].map(kindOf), ['picture', 'picture', 'page', 'design', 'text', '', '', ''])
})
