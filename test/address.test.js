import assert from 'node:assert/strict'
import test from 'node:test'
import { isOutside, place } from '../src/models/address.js'

test('knows a server on this computer by any of its names', () => {
  for (const address of ['http://localhost:8080/v1', 'http://localhost.:8080/v1', 'http://[::1]:1/v1', 'http://[::ffff:127.0.0.1]:1/v1']) assert.equal(place(address), 'here', address)
  assert.equal(place('http://box:8000/v1'), 'near')
})

test('knows which servers are outside the own network', () => {
  for (const inside of ['http://localhost:8080/v1', 'http://127.0.0.1/v1', 'http://[::1]:1/v1', 'http://192.168.0.2/v1', 'http://172.20.1.1/v1', 'http://100.100.1.1/v1', 'http://box:8000/v1', 'https://box.tail1.ts.net/v1', '', 'nonsense']) {
    assert.equal(isOutside(inside), false, inside)
  }
  for (const outside of ['https://api.example.com/v1', 'http://172.40.1.1/v1', 'http://100.1.1.1/v1', 'http://8.8.8.8/v1', 'http://192.168.evil.com/v1']) {
    assert.equal(isOutside(outside), true, outside)
  }
})
