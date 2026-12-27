import assert from 'node:assert/strict'
import { test } from 'node:test'
import { oneByOne } from '../src/one-by-one.js'

test('work that is asked for again while it runs is done once more, and never twice at once', async () => {
  const ends = []
  let now = 0
  const run = oneByOne(async () => {
    assert.equal(++now, 1)
    await new Promise((end) => ends.push(end))
    now--
  })
  const settled = () => new Promise((done) => setImmediate(done))
  const first = run()
  await settled()
  // However often, once more is enough.
  assert.equal(run(), first)
  run()
  assert.equal(ends.length, 1)
  ends[0]()
  await settled()
  assert.equal(ends.length, 2)
  ends[1]()
  await first
  assert.equal(ends.length, 2)
  // And then it begins anew.
  run()
  await settled()
  assert.equal(ends.length, 3)
  ends[2]()
})

test('work that fails can be done again', async () => {
  let tries = 0
  const run = oneByOne(() => {
    if (++tries === 1) throw Error('no')
  })
  await assert.rejects(run(), /no/)
  await run()
  assert.equal(tries, 2)
})
