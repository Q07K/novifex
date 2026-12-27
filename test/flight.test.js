import assert from 'node:assert/strict'
import { test } from 'node:test'
import { milliseconds } from '../src/chat/flight.js'

test('a time of the CSS is the same, however the build writes it', () => {
  assert.equal(milliseconds('200ms'), 200)
  assert.equal(milliseconds('.2s'), 200)
  assert.equal(milliseconds('1s'), 1000)
})
