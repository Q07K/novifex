import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { loose, short } from '../scripts/icon-join.mjs'
import { built, drawing, file, sources, used } from '../scripts/icons.mjs'
import * as icons from '../src/ui/icons.js'

test('the app takes its icons from ui/icons.js only', () => {
  assert.deepEqual(sources().filter(({ text }) => text.includes("'lucide-vue-next'")).map(({ name }) => name), [])
})

test('ui/icons.js is what "npm run icons" writes', () => {
  assert.equal(readFileSync(file, 'utf8').replaceAll('\r\n', '\n'), built())
})

test('rounding leaves no stroke end sticking out or short of what it touched', () => {
  const names = used()
  assert.ok(names.length > 100)
  const bad = names.filter((name) => {
    const before = drawing(name).iconNode
    const after = icons[name]({}, { slots: {}, attrs: {} }).props.iconNode
    // Lucide itself lets a few ends show, such as the slash of an "off" icon.
    return loose(after).length > loose(before).length || short(before, after).length
  })
  assert.deepEqual(bad, [])
})
