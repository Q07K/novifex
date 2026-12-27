import assert from 'node:assert/strict'
import { test } from 'node:test'
import { atRest } from '../src/terminal/rest.js'

/** `pass(ms)` lets time go by, and `calls` holds when `run` was called. */
function start({ mock }) {
  mock.timers.enable({ apis: ['setTimeout', 'Date'] })
  // All that runs within one tick believes that it is the end of it.
  const pass = (ms) => Array.from({ length: ms }, () => mock.timers.tick(1))
  const one = { busy: false, calls: [], pass }
  return Object.assign(one, atRest(() => one.calls.push(Date.now()), () => one.busy, { now: Date.now }))
}

test('a command counts as over when its output rests for a second', (context) => {
  const { typed, printed, pass, calls } = start(context)
  typed('git switch main')
  printed()
  pass(5000)
  assert.deepEqual(calls, [])
  typed('\r')
  pass(600)
  printed()
  pass(600)
  printed()
  pass(999)
  assert.deepEqual(calls, [])
  pass(1)
  assert.deepEqual(calls, [7200])
  // What is printed now belongs to nothing that was sent.
  printed()
  pass(5000)
  assert.equal(calls.length, 1)
})

test('a command that prints nothing counts, too', (context) => {
  const { typed, pass, calls } = start(context)
  typed('git switch -q main\r')
  pass(1000)
  assert.deepEqual(calls, [1000])
})

test('many commands lead to one call in two seconds, and the last one is not forgotten', (context) => {
  const { typed, pass, calls } = start(context)
  typed('\r')
  pass(1000)
  typed('\r')
  pass(1000)
  assert.deepEqual(calls, [1000])
  typed('\r')
  pass(1000)
  assert.deepEqual(calls, [1000, 3000])
})

test('a command that does its work after a silence is seen again', (context) => {
  const one = start(context)
  one.busy = true
  one.typed('git pull\r')
  one.pass(10_000)
  assert.deepEqual(one.calls, [1000])
  one.busy = false
  one.printed()
  one.pass(1000)
  assert.deepEqual(one.calls, [1000, 11_000])
  one.printed()
  one.pass(5000)
  assert.equal(one.calls.length, 2)
})

test('nothing is called once the page is gone', (context) => {
  const { typed, pass, end, calls } = start(context)
  typed('\r')
  end()
  pass(5000)
  assert.deepEqual(calls, [])
})
