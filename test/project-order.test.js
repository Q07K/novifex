import assert from 'node:assert/strict'
import { test } from 'node:test'
import { gapAt, orderWith, stepped } from '../src/projects/order.js'

const head = (folder, pinned = false) => ({ kind: 'folder', id: `folder:${folder}`, folder, pinned })
const chat = (id) => ({ kind: 'chat', id })
// Rows: 0 P, 1 Q, 2 A, 3-6 its chats, 7 B, 8 C, 9 its chat.
const rows = [head('P', true), head('Q', true), head('A'), chat('a1'), chat('a2'), chat('a3'), chat('a4'), head('B'), head('C'), chat('c1')]

test('a dragged project goes to the nearest place between two others of its kind', () => {
  assert.deepEqual(gapAt(rows, 'C', 2.4), { before: 'A', row: 2 })
  // Among the chats of A, the nearer end of A counts.
  assert.deepEqual(gapAt(rows, 'C', 4), { before: 'A', row: 2 })
  assert.deepEqual(gapAt(rows, 'C', 5), { before: 'B', row: 7 })
  assert.deepEqual(gapAt(rows, 'A', 99), { before: '', row: 10 })
  assert.deepEqual(gapAt(rows, 'P', 99), { before: '', row: 2 })
  // Pinned projects stay above the others, however far one is dragged.
  assert.deepEqual(gapAt(rows, 'C', -5), { before: 'A', row: 2 })
})

test('beside itself, a project has nowhere to go', () => {
  assert.equal(gapAt(rows, 'B', 7.2), null)
  assert.equal(gapAt(rows, 'B', 7.8), null)
  assert.equal(gapAt(rows, 'B', 8.2), null)
  assert.equal(gapAt(rows, 'A', 3), null)
  assert.equal(gapAt([head('A')], 'A', 5), null)
  // It went away while it was dragged.
  assert.equal(gapAt(rows, 'gone', 5), null)
})

test('the new order names only the projects of the same kind', () => {
  assert.deepEqual(orderWith(rows, 'C', 'A'), ['C', 'A', 'B'])
  assert.deepEqual(orderWith(rows, 'A', ''), ['B', 'C', 'A'])
  assert.deepEqual(orderWith(rows, 'Q', 'P'), ['Q', 'P'])
  // The one it should go before went away or was pinned in the meantime.
  assert.deepEqual(orderWith(rows, 'A', 'P'), ['A', 'B', 'C'])
  assert.deepEqual(orderWith(rows, 'gone', 'A'), [])
})

test('a key moves a project by one place, and not beyond the others of its kind', () => {
  assert.deepEqual(stepped(rows, 'B', -1), ['B', 'A', 'C'])
  assert.deepEqual(stepped(rows, 'B', 1), ['A', 'C', 'B'])
  assert.deepEqual(stepped(rows, 'A', -1), [])
  assert.deepEqual(stepped(rows, 'C', 1), [])
  assert.deepEqual(stepped(rows, 'gone', 1), [])
})
