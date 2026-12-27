import assert from 'node:assert/strict'
import { test } from 'node:test'
import { asText, blocksOf, find, rowsOf, spotOf } from '../src/review/rows.js'

const change = {
  hunks: [
    { old: 4, new: 4, lines: [[' ', 'a'], ['-', 'let ttl = 1'], ['+', 'let ttl = 1000'], [' ', 'b']] },
    { old: 20, new: 20, lines: [[' ', 'c'], ['+', 'a'], ['-', 'last'], ['\\', 'No newline']] },
  ].map((hunk) => ({ ...hunk, lines: hunk.lines.map(([sign, text]) => ({ sign, text })) })),
}

test('rows have the numbers of both files', () => {
  const rows = rowsOf(change)
  assert.deepEqual(rows.map((row) => (row.gap ? 'gap' : `${row.sign}${row.old ?? ''},${row.now ?? ''}`)), ['gap', ' 4,4', '-5,5', '+6,5', ' 6,6', 'gap', ' 20,20', '+21,21', '-21,22', '\\22,22'])
  assert.equal(rowsOf({ hunks: [{ old: 1, new: 1, lines: [{ sign: '+', text: 'x' }] }] })[0].gap, undefined)
})

test('changed lines show what is different in them', () => {
  const [gone, come] = rowsOf(change).filter((row) => row.mark)
  assert.equal(gone.text.slice(...gone.mark), '')
  assert.equal(come.text.slice(...come.mark), '000')
})

test('lines that changed together are one step for the keyboard', () => {
  assert.deepEqual(blocksOf(rowsOf(change)), [{ from: 2, to: 3 }, { from: 7, to: 9 }])
})

test('a comment finds its line again', () => {
  const rows = rowsOf(change)
  const spot = spotOf(rows[7])
  assert.equal(find(rows, spot), 7)
  assert.equal(find(rows, { ...spot, now: 23 }), 7)
  assert.equal(find(rows, { ...spot, text: 'gone' }), -1)
  assert.equal(asText(rows.slice(1, 4)), ' a\n-let ttl = 1\n+let ttl = 1000')
})
