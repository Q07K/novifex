import assert from 'node:assert/strict'
import { test } from 'node:test'
import { canChoose, costOf, levelAfter } from '../src/chat/levels.js'

test('the arrows move along the scale and stop at its ends', () => {
  assert.equal(levelAfter('ArrowRight', 'low'), 'medium')
  assert.equal(levelAfter('ArrowLeft', 'low'), 'low')
  assert.equal(levelAfter('ArrowRight', 'xhigh'), 'xhigh')
  assert.equal(levelAfter('End', 'low'), 'xhigh')
  // While the server decides, both begin with the first one.
  assert.equal(levelAfter('ArrowRight', ''), 'low')
  assert.equal(levelAfter('ArrowLeft', ''), 'low')
  assert.equal(levelAfter('a', 'low'), undefined)
})

test('a change costs what the server has to read again', () => {
  const meter = { used: 94_000, speed: 2700, effort: 'high', earlier: ['high', null] }
  assert.deepEqual(costOf(meter, 'high'), { tokens: 94_000, time: 94_000_000 / 2700, moved: false, maybe: false })
  assert.equal(costOf(meter, 'low').moved, true)
  assert.equal(costOf(meter, 'low').maybe, false)
  // It has read the chat with its default before and may still have that.
  assert.deepEqual([costOf(meter, '').moved, costOf(meter, '').maybe], [true, true])
  // It has only ever had the default.
  assert.equal(costOf({ used: 9 }, '').moved, false)
  assert.equal(costOf({ used: 9, speed: 0 }, 'low').time, null)
  assert.equal(costOf({ used: 0, speed: 0 }, 'low'), null)
})

test('only a model that surely cannot be told has no choice', () => {
  const said = (efforts) => ({ report: { efforts } })
  assert.equal(canChoose(undefined, 'a', 'a'), true)
  assert.equal(canChoose(said(undefined), 'a', 'a'), true)
  assert.equal(canChoose(said(true), 'a', 'a'), true)
  assert.equal(canChoose(said(false), 'a', 'a'), false)
  // The server was asked about another model.
  assert.equal(canChoose(said(false), 'b', 'a'), true)
})
