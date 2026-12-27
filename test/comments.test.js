import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pinner } from '../src/comments/pins.js'
import { answered, reworded, unanswered } from '../src/comments/rules.js'

const entry = (id, text, agent) => ({ id, text, ...(agent && { agent }) })
const [bigger, blue, round] = [entry('1', 'Bigger'), entry('2', 'And blue'), entry('3', 'And round')]
const done = entry('a', 'Done.', 'a model')
const words = (entries) => entries.map(({ text }) => text)

test('an answer leaves what was written since then waiting', () => {
  const after = answered([bigger, blue], '1', done)
  assert.deepEqual(words(after), ['Bigger', 'Done.', 'And blue'])
  assert.deepEqual(unanswered([...after, round]), [blue, round])
  assert.deepEqual(answered([bigger], 'gone', done), [bigger, done])
  const second = entry('b', 'Bigger still.', 'a model')
  assert.deepEqual(words(answered([bigger, done, blue], '1', second)), ['Bigger', 'Done.', 'Bigger still.', 'And blue'])
})

test('words that were changed in the message box are those of the comment', () => {
  const one = reworded([bigger], '1', 'Bigger', 'Much bigger')
  assert.deepEqual(one, { entries: [entry('1', 'Much bigger')], last: '1' })
  // Two that go together become one, and what came later stays.
  const two = reworded([bigger, blue, round], '2', 'Bigger\nAnd blue', 'Green')
  assert.deepEqual(two, { entries: [entry('1', 'Green'), round], last: '1' })
  assert.deepEqual(reworded([bigger, done, blue], '2', 'And blue', 'Red').entries, [bigger, done, entry('2', 'Red')])
})

test('words that nobody finds again change nothing', () => {
  const all = [bigger, done, blue]
  for (const [last, old, text] of [['2', 'Bigger\nDone.\nAnd blue', 'x'], ['9', 'And blue', 'x'], ['2', 'And blue', ' ']]) assert.deepEqual(reworded(all, last, old, text), { entries: all, last })
})

test('a pin shows only while its place does', () => {
  const marks = []
  Object.assign(globalThis, { innerWidth: 400, innerHeight: 300, document: { createElementNS: () => ({ style: {}, remove() {} }) } })
  const element = { isConnected: true, ownerDocument: { defaultView: {} }, box: { x: 0, y: 0, width: 400, height: 20 } }
  const pins = pinner({ append: (mark) => marks.push(mark) }, () => element, (one) => one.box)
  pins.set([{ id: 'x', label: '1', old: {}, at: { x: 1, y: 0 } }])
  const shown = (y) => {
    element.box.y = y
    pins.draw()
    return marks[0].style.display === 'block' && marks[0].style.top
  }
  assert.equal(shown(100), '72px')
  assert.equal(marks[0].style.left, '372px', 'it stays inside at the right edge')
  assert.equal(shown(5), '0px')
  assert.equal(shown(-900), false)
  assert.equal(shown(900), false)
  assert.deepEqual(pins.about('x'), { id: 'x', at: { x: 1, y: 0 }, box: element.box, gone: false })
  // The frame around it has gone.
  element.ownerDocument.defaultView = null
  assert.equal(shown(100), false)
  assert.equal(pins.about('x').gone, true)
  assert.equal(pins.about('y'), null)
})
