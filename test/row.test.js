import assert from 'node:assert/strict'
import { test } from 'node:test'
import { choose, keep, leftOf, nextOf, together, twoOf, withIt } from '../src/layout/row.js'

test('two letters stand for a title', () => {
  assert.deepEqual(['로그인 풀림', 'session.ts', '새 채팅', '.env', '🙂 웃음', '🙂', 'é́a', '', 'A'].map(twoOf), ['로그', 'se', '새 채', 'en', '웃음', '🙂', 'é́a'.normalize('NFC'), '', 'A'])
  assert.equal(twoOf('한글'.normalize('NFD')), '한글')
})

const tabs = ['a', 'b', 'c', 'd', 'e']
const one = { active: 'b', chosen: ['b'], anchor: 'b' }
const press = (state, id, how) => choose(tabs, state, id, how)

test('Shift chooses from the last tab that was pressed without it, in both directions', () => {
  const three = press(one, 'd', { shift: true })
  assert.deepEqual(three, { active: 'd', chosen: ['b', 'c', 'd'], anchor: 'b' })
  assert.deepEqual(press(three, 'a', { shift: true }), { active: 'a', chosen: ['a', 'b'], anchor: 'b' })
  assert.deepEqual(press(three, 'c'), { active: 'c', chosen: ['c'], anchor: 'c' })
  // The anchor may have been closed.
  assert.deepEqual(press({ ...one, anchor: 'gone' }, 'c', { shift: true }), { active: 'c', chosen: ['b', 'c'], anchor: 'b' })
})

test('Ctrl adds one or takes one out, but never the last', () => {
  const two = press(one, 'e', { ctrl: true })
  assert.deepEqual(two, { active: 'e', chosen: ['b', 'e'], anchor: 'e' })
  assert.deepEqual(press(two, 'e', { ctrl: true }), one)
  assert.deepEqual(press(two, 'b', { ctrl: true }), { active: 'e', chosen: ['e'], anchor: 'e' })
  assert.deepEqual(press(one, 'b', { ctrl: true }), one)
  assert.deepEqual(press(two, 'c', { ctrl: true, shift: true }), { active: 'c', chosen: ['b', 'c', 'd', 'e'], anchor: 'e' })
})

test('what is chosen moves together and keeps its order', () => {
  assert.deepEqual(withIt(tabs, ['e', 'a', 'c'], 'c'), ['a', 'c', 'e'])
  assert.deepEqual(withIt(tabs, ['a', 'c'], 'd'), ['d'])
  assert.deepEqual(together(tabs, ['a', 'c', 'e'], 'd'), ['b', 'a', 'c', 'e', 'd'])
  assert.deepEqual(together(tabs, ['a', 'c']), ['b', 'd', 'e', 'a', 'c'])
  // The place is one of those that move, or in another row.
  assert.deepEqual(together(tabs, ['b', 'c'], 'c'), ['a', 'b', 'c', 'd', 'e'])
  assert.deepEqual(together(['x', 'y'], ['a', 'c'], 'y'), ['x', 'a', 'c', 'y'])
})

test('what has gone is not chosen any more', () => {
  const some = { chosen: ['b', 'c', 'd'], anchor: 'b' }
  assert.deepEqual(leftOf(['a', 'c', 'd'], some, 'c'), { chosen: ['c', 'd'], anchor: 'c' })
  assert.deepEqual(leftOf(['a', 'c', 'd'], some, 'a'), { chosen: ['a'], anchor: 'a' })
})

test('the next × stays under the mouse while tabs close one after the other', () => {
  /** Where each `×` is, counted from the start of the row to the end of the tab. */
  const ends = (widths) => widths.map((_, n) => widths.slice(0, n + 1).reduce((a, b) => a + b, 0) + 6 * n)
  const wide = [120, 120, 150, 90]
  for (const n of [0, 1, 2]) assert.equal(ends(keep(wide, n, 0).widths)[n], ends(wide)[n])
  // After the last one, the row still ends at the same place.
  const last = keep(wide, 3, 0)
  assert.equal(ends(last.widths).at(-1), ends(wide).at(-1))
  assert.equal(last.room, 0)
  // Nothing grows beyond a whole tab, and the rest stays free.
  assert.deepEqual(keep([232, 232], 1, 0), { widths: [232], room: 238 })
  assert.deepEqual(keep([232], 0, 0), { widths: [], room: 0 })
  // Without room for all, the shown one keeps a place for its `×`.
  const narrow = [88, ...Array(9).fill(64)]
  const { widths } = keep(narrow, 9, 0)
  assert.deepEqual([widths[0], widths[1], ends(widths).at(-1)], [88, 72.75, ends(narrow).at(-1)])
})

test('after some have gone, one of those chosen with them shows, or else the next one', () => {
  const some = { active: 'c', chosen: ['a', 'c', 'e'] }
  assert.equal(nextOf(tabs, some, ['b']), 'c')
  assert.equal(nextOf(tabs, some, ['a', 'c']), 'e')
  assert.equal(nextOf(tabs, some, ['a', 'c', 'e']), 'd')
  assert.equal(nextOf(tabs, { active: 'e', chosen: ['e'] }, ['e']), 'd')
  assert.equal(nextOf(tabs, some, tabs), '')
})
