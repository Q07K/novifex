import assert from 'node:assert/strict'
import { test } from 'node:test'
import { rowsOf } from '../src/layout/chats.js'
import { folderOf, inOrder, isOrdered, keyOf, looksWith, namesOf, placed, projectIn, projectsOf, shownExtras, startFrom } from '../src/projects/rules.js'

const card = (id, more) => ({ id, title: id, folder: 'C:\\work\\shop', kind: 'main', state: 'idle', changed: 0, ...more })
const byId = (...cards) => Object.fromEntries(cards.map((one) => [one.id, one]))
const cards = byId(card('a', { changed: 3 }), card('copy', { folder: 'C:\\home\\shop-1', copy_of: 'C:\\work\\shop' }), card('b', { folder: 'C:\\work\\blog', changed: 2 }), card('t', { kind: 'test', folder: 'C:\\tmp\\x' }))
const looks = {
  'c:/work/shop/': { folder: 'C:\\work\\shop', name: '가게', colour: 'blue', pinned: false },
  'c:/work/docs/': { folder: 'C:\\work\\docs', name: '', colour: '', pinned: true },
  'c:/work/old/': { folder: 'C:\\work\\old', name: 'old one', colour: 'red', pinned: false },
}

test('a tab belongs to the project of its chat or of its folder', () => {
  const of = (at) => folderOf(at, cards)
  assert.equal(of({ pane: 'chat', chat: 'copy' }), 'C:\\work\\shop')
  assert.equal(of({ pane: 'browser', chat: 'b' }), 'C:\\work\\blog')
  assert.equal(of({ pane: 'terminal', folder: 'c:/home/shop-1' }), 'C:\\work\\shop')
  assert.equal(of({ pane: 'files', folder: 'C:\\new', chat: 'gone' }), 'C:\\new')
  // The whole app, a model test and a browser without a chat have none.
  for (const at of [{ pane: 'extend', folder: 'C:\\work\\shop' }, { pane: 'settings' }, { pane: 'chat', chat: 't' }, { pane: 'browser' }, { pane: 'new' }]) assert.equal(of(at), '')
})

test('a project is called what the person calls it, and otherwise like its folder', () => {
  const all = projectsOf(cards, looks)
  assert.deepEqual([...all.values()].map(({ name, short, colour, pinned }) => [name, short, colour, pinned]), [['가게', 'shop', 'blue', false], ['blog', 'blog', '', false], ['docs', 'docs', '', true]])
  // Nobody worked in these yet, or not any more.
  assert.equal(projectIn('C:\\work\\old\\', all, looks).name, 'old one')
  assert.equal(projectIn('/srv/api', all, looks).name, 'api')
  // Whatever stands in the file, the list is there.
  assert.equal(projectsOf(cards, { 'c:/work/shop/': { folder: 5, name: null, colour: 7, pinned: 'yes' }, x: { pinned: true } }).get('c:/work/shop/').name, 'shop')
  assert.equal(projectsOf(cards, null).size, 2)
})

test('folders with the same name can be told apart', () => {
  assert.deepEqual(namesOf(['/a/web', 'C:\\b\\web', '/c']), { '/a/web': 'a/web', 'C:\\b\\web': 'b/web', '/c': 'c' })
})

test('a look is kept only as long as something is in it', () => {
  const folder = 'C:\\Work\\Shop'
  const key = keyOf(folder)
  const one = looksWith(undefined, folder, { colour: 'teal' })
  assert.deepEqual(one, { [key]: { folder, name: '', colour: 'teal', icon: '', pinned: false } })
  assert.deepEqual(looksWith(one, 'c:/work/shop/', { pinned: true })[key].colour, 'teal')
  // It can be the name of the folder: next to one with the same name, the list shows more than that.
  assert.equal(looksWith(one, folder, { name: ' Shop ' })[key].name, 'Shop')
  assert.equal(looksWith(one, folder, { colour: '' }), null)
  assert.deepEqual(Object.keys(looksWith(looks, 'C:\\work\\docs', { pinned: false })), ['c:/work/shop/', 'c:/work/old/'])
})

test('the icon of a project is kept and reaches its row in the list', () => {
  const folder = 'C:\\Work\\Shop'
  const one = looksWith(undefined, folder, { icon: 'cart' })
  assert.equal(one[keyOf(folder)].icon, 'cart')
  // A folder is what a project has without a choice, so nothing is left of the look.
  assert.equal(looksWith(one, folder, { icon: '' }), null)
  assert.equal(rowsOf([{ id: 'a', folder, state: 'idle' }], { looks: one })[0].icon, 'cart')
})

test('pinned projects come first, also without a chat', () => {
  // Where Korean names go among English ones depends on the language of the computer.
  const rows = (more, options) => rowsOf(cards, { looks: { ...looks, 'c:/work/shop/': { folder: 'C:\\work\\shop', name: 'store' }, ...more }, ...options }).map((row) => (row.kind === 'folder' ? `[${row.name} ${row.count}]` : row.id))
  assert.deepEqual(rows(), ['[docs 0]', '[blog 1]', 'b', '[store 2]', 'a', 'copy'])
  assert.deepEqual(rows({ 'c:/work/blog/': { folder: 'C:\\work\\blog', pinned: true } }), ['[blog 1]', 'b', '[docs 0]', '[store 2]', 'a', 'copy'])
  assert.deepEqual(rows({}, { folded: ['c:/work/shop'] }), ['[docs 0]', '[blog 1]', 'b', '[store 2]'])
  assert.deepEqual(rows({}, { search: 'b' }), ['[blog 1]', 'b'])
})

test('the other projects follow by name, wherever somebody worked last', () => {
  const names = (looks, more) => rowsOf({ ...cards, ...more }, { looks }).filter((row) => row.kind === 'folder').map((row) => row.name)
  assert.deepEqual(names({}), ['blog', 'shop'])
  assert.deepEqual(names({}, byId(card('z', { folder: 'C:\\work\\api', changed: 1 }))), ['api', 'blog', 'shop'])
  assert.deepEqual(names({ 'c:/work/shop/': { folder: 'C:\\work\\shop', name: 'A shop' } }), ['A shop', 'blog'])
})

test('a project that the person keeps is in the list without a chat', () => {
  const kept = looksWith(undefined, 'C:\\work\\new', { kept: true })
  assert.deepEqual(rowsOf(cards, { looks: kept }).map((row) => row.name ?? row.id), ['blog', 'b', 'new', 'shop', 'a', 'copy'])
  assert.deepEqual(rowsOf({}, { looks: kept }).map((row) => row.name), ['new'])
  assert.deepEqual(rowsOf(cards, { looks: kept, search: 'b' }).map((row) => row.name ?? row.id), ['blog', 'b'])
  // It stays after all of its look is taken away, until it is not kept any more.
  assert.equal(looksWith(kept, 'C:\\work\\new', { colour: '' })['c:/work/new/'].kept, true)
  assert.equal(looksWith(kept, 'C:\\work\\new', { kept: false }), null)
})

test('the order that the person made is kept, and what is new comes first', () => {
  const folders = ['C:\\work\\shop', 'C:\\work\\blog']
  const looks = placed({ 'c:/work/blog/': { folder: folders[1], colour: 'red' } }, folders)
  assert.deepEqual(Object.values(looks).map(({ folder, place }) => [folder, place]).sort(), [[folders[1], 1], [folders[0], 0]].sort())
  assert.equal(looks['c:/work/blog/'].colour, 'red')
  const names = (looks, more) => inOrder([...projectsOf({ ...cards, ...more }, looks).values()]).map(({ name }) => name)
  assert.deepEqual(names(looks), ['shop', 'blog'])
  assert.deepEqual(names(looks, byId(card('z', { folder: 'C:\\work\\zoo' }), card('y', { folder: 'C:\\work\\api' }))), ['api', 'zoo', 'shop', 'blog'])
  // A pin comes before every place.
  assert.deepEqual(names({ ...looks, 'c:/work/docs/': { folder: 'C:\\work\\docs', pinned: true } }), ['docs', 'shop', 'blog'])
  // Another change leaves the place alone, and whatever stands in the file, the list is there.
  assert.equal(looksWith(looks, folders[0], { colour: 'teal' })['c:/work/shop/'].place, 0)
  assert.deepEqual(names({ 'c:/work/shop/': { folder: folders[0], place: 'first' } }), ['blog', 'shop'])
})

test('by name again, only the places are gone', () => {
  const looks = placed({ 'c:/work/blog/': { folder: 'C:\\work\\blog', colour: 'red' } }, ['C:\\work\\shop', 'C:\\work\\blog'])
  assert.equal(isOrdered(looks), true)
  const after = placed(looks, [])
  assert.equal(isOrdered(after), false)
  assert.deepEqual(after, { 'c:/work/blog/': { folder: 'C:\\work\\blog', name: '', colour: 'red', icon: '', pinned: false } })
  assert.equal(isOrdered(null), false)
})

test('how new chats of a project begin is kept only where the person decided', () => {
  const folder = 'C:\\work\\shop'
  const one = looksWith(undefined, folder, { start: { worktree: true, extras: { browser: false } } })
  assert.deepEqual(one[keyOf(folder)].start, { worktree: true, extras: { browser: false } })
  assert.deepEqual(projectIn(folder, new Map(), one).start, { worktree: true, extras: { browser: false } })
  // Another change leaves it alone.
  assert.equal(looksWith(one, folder, { colour: 'teal' })[keyOf(folder)].start.worktree, true)
  // Nothing decided is nothing written.
  assert.equal(looksWith(one, folder, { start: { worktree: false, extras: {} } }), null)
  assert.deepEqual(projectIn(folder, new Map(), undefined).start, {})
})

test('suggestions are on only where the person turned them on', () => {
  const folder = 'C:\\work\\shop'
  const one = looksWith(undefined, folder, { suggest: true })
  assert.equal(one[keyOf(folder)].suggest, true)
  assert.equal(looksWith(one, folder, { colour: 'teal' })[keyOf(folder)].suggest, true)
  assert.equal(projectIn(folder, new Map(), one).suggest, true)
  assert.equal(looksWith(one, folder, { suggest: false }), null)
  assert.equal(projectIn(folder, new Map(), undefined).suggest, false)
})

test('the choices of the form become only what differs from the usual', () => {
  const usual = { helper: false, browser: null, panes: null }
  assert.deepEqual(startFrom(false, { helper: false, browser: true, panes: true }, usual), { worktree: false, extras: {} })
  assert.deepEqual(startFrom(true, { helper: true, browser: false, panes: true }, usual), { worktree: true, extras: { helper: true, browser: false } })
  assert.deepEqual(shownExtras({ extras: { browser: false, helper: true } }, usual), { helper: true, browser: false, panes: true })
  assert.deepEqual(shownExtras({}, usual), { helper: false, browser: true, panes: true })
})
