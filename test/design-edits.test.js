import assert from 'node:assert/strict'
import { test } from 'node:test'
import { textOf, withChange, withUnit } from '../src/design/edits.js'

const base = '<h1>Orders</h1><p>Twelve</p><button>Send</button>'

test('changes of several elements go into one text, and each can be taken back', () => {
  let changes = []
  const make = (mark, name, value) => (changes = withChange(base, changes, { mark, selector: '', name, value }))
  make(0, 'words', 'Orders\nof <today>')
  make(1, 'color', '#aa0000')
  make(1, 'words', 'Thirteen')
  make(2, 'padding', '8px')
  make(1, 'color', '#00aa00')
  assert.equal(changes.length, 4, 'the same thing of the same element again is one change')
  assert.equal(textOf({ base, changes }), '<h1>Orders\nof &lt;today&gt;</h1><p style="color: #00aa00">Thirteen</p><button style="padding: 8px">Send</button>')
  assert.equal(textOf({ base, changes: changes.toSpliced(1, 1) }), '<h1>Orders\nof &lt;today&gt;</h1><p>Thirteen</p><button style="padding: 8px">Send</button>')
  assert.equal(textOf({ base, changes: [] }), base)
})

test('words that were typed back are no change', () => {
  const one = { mark: 1, selector: 'p', name: 'words', value: 'Thirteen' }
  const changes = withChange(base, [], one)
  assert.deepEqual(withChange(base, changes, { ...one, value: 'Twelve' }), [])
})

test('a size without a unit is one in pixels', () => {
  assert.deepEqual(['36', ' 8 16 ', '1.5rem', '0 auto', '-4', '.5em 2', 'calc(100% - 8px)', '50%', ''].map(withUnit), ['36px', '8px 16px', '1.5rem', '0px auto', '-4px', '.5em 2px', 'calc(100% - 8px)', '50%', ''])
})
