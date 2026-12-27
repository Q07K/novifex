import assert from 'node:assert/strict'
import { test } from 'node:test'
import { labelsOf } from '../src/projects/labels.js'
import { folderOf, projectIn, projectsOf } from '../src/projects/rules.js'

const [shop, copy, old, api] = ['C:\\work\\shop', 'C:\\home\\shop-1', 'C:\\old\\store', '/srv/api']
const card = (id, more) => ({ id, kind: 'main', changed: 0, ...more })
const cards = { a: card('a', { folder: shop, changed: 2 }), b: card('b', { folder: copy, copy_of: shop }), c: card('c', { folder: old, changed: 1 }) }

/** As in projects.js. */
const labels = (folders, looks) => labelsOf(folders, (folder) => projectIn(folderOf({ folder }, cards), projectsOf(cards, looks), looks))

test('a folder in a list is called what the person calls its project', () => {
  const looks = { 'c:/work/shop/': { folder: shop, name: '가게' } }
  assert.deepEqual(labels([shop, old, api], looks), { [shop]: '가게', [old]: 'store', [api]: 'api' })
  // The settings write a folder in small letters.
  assert.deepEqual(labels(['c:/work/shop'], looks), { 'c:/work/shop': '가게' })
})

test('the path comes with it where two could be mixed up', () => {
  // A person can give one name twice.
  const looks = { 'c:/work/shop/': { folder: shop, name: 'Store' } }
  assert.deepEqual(labels([shop, old, api], looks), { [shop]: `Store (${shop})`, [old]: `store (${old})`, [api]: 'api' })
})

test('a copy is told apart from its project', () => {
  assert.deepEqual(labels([shop, copy]), { [shop]: 'shop', [copy]: 'shop (shop-1)' })
  const looks = { 'c:/work/shop/': { folder: shop, name: 'Store' } }
  assert.equal(labels([copy, old], looks)[copy], `Store (${copy})`)
})
