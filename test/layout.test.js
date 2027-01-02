import assert from 'node:assert/strict'
import { globSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chatFor, rowsOf } from '../src/layout/chats.js'
import { grouped, shownOf } from '../src/layout/notices.js'
import { placeFor } from '../src/ui/menu-keys.js'
import { CORNER, leaf, least, leaves, pack, place, roomFor, shareFor, split, unpack, without } from '../src/layout/tree.js'

const root = new URL('../', import.meta.url)
const box = { x: 0, y: 0, w: 1000, h: 600 }
const tabs = (node) => leaves(node).map((l) => l.tabs.join())

test('the same message is shown once, but each button stays', () => {
  const back = (chat) => ({ label: 'Bring back', run: () => chat })
  const groups = grouped([
    { id: 1, text: 'Removed: Fix', kind: 'done', act: back('a') },
    { id: 2, text: 'Removed: Fix', kind: 'done', act: back('b') },
    { id: 3, text: 'The server is gone', kind: 'problem' },
    { id: 4, text: 'The server is gone', kind: 'problem' },
    { id: 5, text: 'Saved', kind: 'done' },
    { id: 6, text: 'Copied', kind: 'done' },
  ])
  assert.deepEqual(groups.map(({ ids }) => ids), [[1], [2], [3, 4], [5], [6]])
  assert.equal(new Set(groups.map(({ key }) => key)).size, groups.length)
  assert.deepEqual(shownOf(groups).map(({ text, act }) => act?.run() ?? text), ['a', 'b', 'Saved', 'Copied'])
})

test('panes are cut in two and given back', () => {
  const [a, b, c] = [leaf(['a']), leaf(['b']), leaf(['c'])]
  let root = split(a, a.id, 'right', b)
  root = split(root, b.id, 'top', c)
  assert.deepEqual(tabs(root), ['a', 'c', 'b'])
  const { leaves: placed, forks } = place(root, box)
  assert.deepEqual(placed.map((p) => p.box), [
    { x: 0, y: 0, w: 500, h: 600 },
    { x: 500, y: 0, w: 500, h: 300 },
    { x: 500, y: 300, w: 500, h: 300 },
  ])
  assert.equal(forks.length, 2)
  assert.deepEqual(tabs(without(root, c.id)), ['a', 'b'])
  assert.equal(without(a, a.id), a)
})

test('no pane gets too small', () => {
  const root = split(leaf(['a']), 'other', 'right', leaf(['b']))
  assert.deepEqual(tabs(root), ['a'])
  const two = split(root, root.id, 'right', leaf(['b']))
  two.at = 0.05
  assert.deepEqual(place(two, box).leaves.map((p) => p.box.w), [280, 720])
  assert.equal(roomFor('right', { w: 500, h: 600 }), false)
  assert.equal(roomFor('bottom', { w: 500, h: 600 }), true)
})

test('the pane under the buttons of the window has place for a tab', () => {
  const [a, b, c] = [leaf(['a']), leaf(['b']), leaf(['c'])]
  const widths = (root) => place(root, box, CORNER).leaves.map((p) => [p.leaf.active, p.box.w])
  const two = split(a, a.id, 'right', b, 0.95)
  assert.deepEqual(widths(two), [['a', 624], ['b', 376]])
  // What lies below does not need it, but it stands in the same column.
  assert.deepEqual(widths(split(two, b.id, 'bottom', c)), [['a', 624], ['b', 376], ['c', 376]])
  const [top, left, right] = [leaf(['a']), leaf(['b']), leaf(['c'])]
  assert.equal(least(split(top, top.id, 'bottom', split(left, left.id, 'right', right)), CORNER).w, 560)
  assert.equal(roomFor('right', { w: 655, h: 600 }, CORNER), false)
  assert.equal(roomFor('right', { w: 656, h: 600 }, CORNER), true)
})

test('questions on the side get a pane only where the chat keeps its width', () => {
  const main = (w) => Math.round(w * shareFor(w))
  // The text of a chat with its margins and scroll bars takes 744, and 8 lie around its page.
  assert.deepEqual([1600, 1184, 1144].map(main), [1160, 752, 752])
  assert.equal(main(1120), 752)
  assert.deepEqual([1119, 960, 720].map(main), [0, 0, 0])
  const [a, b] = [leaf(['a']), leaf(['b'])]
  assert.deepEqual(place(split(a, a.id, 'right', b, 0.7), box).leaves.map((p) => p.box.w), [700, 300])
})

test('a layout comes back from the settings, without what is gone or broken', () => {
  const [a, b] = [leaf(['x', 'y'], 'x'), leaf(['z'])]
  const root = split(a, a.id, 'bottom', b)
  root.at = 0.3
  const saved = JSON.parse(JSON.stringify(pack(root, (id) => ({ pane: id }))))
  const back = unpack(saved, () => true)
  assert.deepEqual(pack(back.root, (id) => back.tabs.find((tab) => tab.id === id).at), saved)
  assert.deepEqual(unpack(saved, (at) => at.pane === 'y').tabs.map((tab) => tab.at.pane), ['y'])
  assert.equal(unpack(saved, (at) => at.pane === 'y').root.tabs.length, 1)
  for (const broken of [null, 1, 'x', {}, [], { tabs: [] }, { tabs: 5 }, { a: 1 }, { a: { tabs: [] }, b: null }]) assert.equal(unpack(broken, () => true), null)
  const one = { tabs: [{ pane: 'a' }], active: 9 }
  const many = { a: { a: one, b: one }, b: { a: one, b: { a: one, b: one } }, at: 'x' }
  assert.equal(leaves(unpack(many, () => true).root).length, 4)
})

const card = (id, more) => ({ id, title: id, folder: '/w/shop', kind: 'main', state: 'idle', changed: 0, ...more })
const listed = (cards, options) => rowsOf(Object.fromEntries(cards.map((c) => [c.id, c])), options).map((row) => row.name ?? row.id)

test('chats stand under their folder, newest first, with those at work on top', () => {
  const cards = [
    card('old', { changed: 1 }),
    card('new', { changed: 5 }),
    card('busy1', { state: 'writing', changed: 2 }),
    card('busy2', { state: 'running', changed: 9 }),
    card('else', { folder: 'C:\\w\\other', changed: 7 }),
  ]
  assert.deepEqual(listed(cards), ['other', 'else', 'shop', 'busy2', 'busy1', 'new', 'old'])
  // One more line in the first chat does not swap the two.
  cards[2].changed = 10
  assert.deepEqual(listed(cards).slice(2, 5), ['shop', 'busy2', 'busy1'])
  assert.deepEqual(listed(cards, { folded: ['/w/shop'] }), ['other', 'else', 'shop'])
  assert.deepEqual(listed(cards, { folded: ['/w/shop'], search: 'US 1' }), ['shop', 'busy1'])
})

test('the chats of a project can be sorted in other ways', () => {
  // The id of a chat begins with the time when it was made, see new_id in clock.rs.
  const cards = [card('m1', { title: 'beta', changed: 9 }), card('m2', { title: 'alpha', changed: 1 }), card('m3', { title: 'gamma', changed: 5, state: 'running' }), card('m4', { title: 'delta', folder: '/w/also', changed: 7 })]
  const sorted = (sort, rising) => listed(cards, { sort, rising }).join(' ')
  assert.equal(sorted('changed', false), 'also m4 shop m3 m1 m2')
  assert.equal(sorted('changed', true), 'also m4 shop m2 m1 m3')
  assert.equal(sorted('created', false), 'also m4 shop m3 m2 m1')
  assert.equal(sorted('created', true), 'also m4 shop m1 m2 m3')
  assert.equal(sorted('name', true), 'also m4 shop m2 m1 m3')
  assert.equal(sorted('name', false), 'also m4 shop m3 m1 m2')
  // Whatever was kept from another version, the list is there.
  assert.equal(sorted('size', false), sorted('changed', false))
  assert.equal(sorted('toString', false), sorted('changed', false))
})

test('helpers and side chats are only shown under a chat that is open', () => {
  const cards = [card('a', { changed: 9 }), card('b'), card('help', { kind: 'agent', parent: 'a' }), card('side', { kind: 'side', parent: 'help', changed: 1 }), card('lost', { kind: 'side', parent: 'gone' })]
  assert.deepEqual(listed(cards), ['shop', 'a', 'lost', 'b'])
  assert.deepEqual(listed(cards, { open: new Set(['a']) }), ['shop', 'a', 'side', 'help', 'lost', 'b'])
  assert.deepEqual(listed(cards, { open: new Set(['side']) }), ['shop', 'a', 'side', 'help', 'lost', 'b'])
  assert.deepEqual(listed(cards, { search: 'help' }), ['shop', 'help'])
})

test('a chat that works in a copy stands under the folder it was copied from', () => {
  const cards = Object.fromEntries([card('plain', { changed: 2 }), card('copy', { folder: '/home/worktrees/shop-1', copy_of: '/w/shop', changed: 1 })].map((c) => [c.id, c]))
  assert.deepEqual(rowsOf(cards).map((row) => row.name ?? row.id), ['shop', 'plain', 'copy'])
})

test('chats of a model test are not in the list', () => {
  assert.deepEqual(listed([card('mine'), card('trial', { kind: 'test', state: 'writing', folder: '/tmp/x' })]), ['shop', 'mine'])
})

test('a new tab belongs to the chat of its pane, or to the one beside it that was used last', () => {
  assert.equal(chatFor('a', ['a', 'b'], ['a', 'b']), 'a')
  assert.equal(chatFor(undefined, [undefined, 'a', 'b'], ['b', 'a', 'far away']), 'a')
  assert.equal(chatFor(undefined, [undefined, 'never used'], []), 'never used')
  assert.equal(chatFor(undefined, [undefined], ['far away']), undefined)
})

test('the keys of a menu', () => {
  const names = ['Open', 'Rename', 'Remove', '새 채팅', '설정']
  assert.deepEqual(['ArrowDown', 'ArrowUp', 'Home', 'End', 'r', 'R', 'ㅅ', 'x', ' ', 'Tab'].map((key) => placeFor(key, 1, names)), [2, 0, 0, 4, 2, 2, 3, -1, -1, -1])
  assert.deepEqual(['ArrowDown', 'ArrowUp', 'o'].map((key) => placeFor(key, 4, names)), [0, 3, 0])
  assert.deepEqual(['ArrowDown', 'ArrowUp'].map((key) => placeFor(key, -1, names)), [0, 4])
})

test('an id made out of another one cannot be the id of something else', () => {
  // useId() gives numbers with a dash between them, such as v-1 and v-1-0. So `${id}-${n}` can be the id of another part.
  for (const file of globSync('src/**/*.vue', { cwd: fileURLToPath(root) })) {
    assert.doesNotMatch(readFileSync(new URL(file.replaceAll('\\', '/'), root), 'utf8'), /\$\{id\}-(\$|\d)/, `${file}: put a word between the two`)
  }
})
