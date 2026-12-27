import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { beforeEach, test } from 'node:test'
import { nextTick, reactive } from 'vue'

// Several tabs that are chosen together: how they are chosen, move, close and come back. The engine, the program around the page and
// the keyboard are stand-ins.
const stand = {
  'engine.js': 'export const on = () => () => {}; export const ask = async () => {}; export const translateWith = () => {}',
  'store.js': 'export const state = app.state; export const foldersIn = (cards) => [...new Set(Object.values(cards).map((card) => card.folder).filter(Boolean))]; export const notice = (text, kind) => app.said.push([text, kind]); export const readSettings = async () => {}; export const saveSettings = async () => {}',
  'host.js': 'export const inApp = false; export const beforeClose = new Set(); export const closeWindow = async () => {}; export const keepPage = async () => {}; export const callAttention = () => {}',
  'panes.js': "export const panes = Object.fromEntries(['chat', 'new', 'files', 'settings'].map((name) => [name, { title: () => name }])); panes.shell = { title: () => 'shell', goesOn: async () => false }; export const nameOf = ({ chat }) => ({ project: '', title: chat, name: chat })",
  'keyboard.js': 'export const enter = (id) => (app.keyboard = id); export const forgetPlace = () => {}; export const isFree = () => false; export const rememberPlace = () => {}; export const watchKeyboard = () => {}',
  'travel.js': 'export const tearOff = () => {}',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const app = (globalThis.app = { said: [], keyboard: '', state: reactive({ cards: {}, chats: {}, asks: {}, ready: true, settings: { values: {} } }) })
globalThis.location = { search: '' }
globalThis.localStorage = { getItem: () => null, setItem() {} }
globalThis.document = { hasFocus: () => true, getElementById: (id) => ({ focus: () => (app.keyboard = id) }), title: '' }
globalThis.addEventListener = () => {}
globalThis.BroadcastChannel = class {
  postMessage() {}
}
const { allWith, bring, canSplit, chosenIn, closeAll, closeOthers, enterTab, layout, lead, moveAll, moveTab, open, pick, put, remove, reopen, show, showFor, shown, splitWith, step, tabOf } = await import('../src/layout/layout.js')
const { leaf, leaves, pack } = await import('../src/layout/tree.js')

const chat = (name) => ({ pane: 'chat', chat: name })
/** The tabs have the names of their chats as ids. */
const fill = (names, to = { pane: layout.focus }) => names.split('').forEach((name) => bring(chat(name), to, { id: name }))
/** What stands in the panes. What is chosen has capital letters, and the tab in front has a star. */
const now = () => leaves(layout.root).map((pane) => pane.tabs.map((id) => {
  const name = tabOf(id).at.chat ?? tabOf(id).at.pane
  return `${chosenIn(pane).includes(id) ? name.toUpperCase() : name}${id === pane.active ? '*' : ''}`
}).join(' '))
const [shift, ctrl] = [{ shift: true }, { ctrl: true }]

beforeEach(() => {
  remove(layout.tabs.map(({ id }) => id))
  Object.assign(layout, { root: leaf(), size: { w: 1200, h: 800 }, dialog: null })
  layout.focus = layout.root.id
  app.state.cards = Object.fromEntries('abcdefgh'.split('').map((id) => [id, { id, title: id, kind: 'main', state: 'idle', changed: 1, folder: `/${id}` }]))
  app.said = []
  fill('abcde')
})

test('several are chosen as in Chrome, and a plain press leaves one', () => {
  assert.deepEqual(now(), ['a b c d E*'])
  show('b')
  pick('d', shift)
  assert.deepEqual(now(), ['a B C D* e'])
  pick('c', ctrl)
  assert.deepEqual(now(), ['a B c D* e'])
  assert.deepEqual(allWith('b'), ['b', 'd'])
  assert.deepEqual(allWith('a'), ['a'])
  lead('b')
  assert.deepEqual(now(), ['a B* c D e'])
  show('a')
  assert.deepEqual(now(), ['A* b c d e'])
})

test('while several are chosen, the keyboard is at the tab, because the next key is for all', async () => {
  show('b')
  assert.equal(app.keyboard, 'b')
  pick('d', shift)
  enterTab()
  await nextTick()
  assert.equal(app.keyboard, 'tab-d')
})

test('only one pane has several', () => {
  splitWith('e', 'right')
  fill('fg')
  pick('f', ctrl)
  assert.deepEqual(now(), ['a b c D*', 'e F* G'])
  pick('b', ctrl)
  assert.deepEqual(now(), ['a B* c D', 'e F* g'])
  assert.equal(layout.focus, leaves(layout.root)[0].id)
})

test('they move together and stay chosen', () => {
  show('a')
  pick('c', ctrl)
  moveAll('a', { pane: layout.focus, before: 'e' })
  assert.deepEqual(now(), ['b d A* C e'])
  // The place is one of theirs.
  moveAll('c', { pane: layout.focus, before: 'c' })
  assert.deepEqual(now(), ['b d A C* e'])
  moveTab(-1)
  assert.deepEqual(now(), ['b A C* d e'])
  moveTab(1)
  moveTab(1)
  assert.deepEqual(now(), ['b d e A C*'])
})

test('all of them go into a new half, or into the next pane', () => {
  show('b')
  pick('d', ctrl)
  splitWith('d', 'right')
  assert.deepEqual(now(), ['a c E*', 'B D*'])
  moveTab(-1)
  assert.deepEqual(now(), ['a c e B D*'])
})

test('a pane that all of them leave is no fourth pane', () => {
  splitWith('e', 'right')
  layout.size = { w: 4000, h: 2000 }
  const [left, right] = leaves(layout.root)
  assert.equal(canSplit(right.id, 'right', ['e']), false)
  assert.equal(canSplit(left.id, 'left', ['e']), true)
  fill('f')
  assert.equal(canSplit(right.id, 'right', ['e', 'f']), false)
  assert.equal(canSplit(right.id, 'right', ['e']), true)
})

test('with every tab chosen, a cut makes a new chat', () => {
  show('a')
  pick('e', shift)
  splitWith('e', 'right')
  assert.deepEqual(now(), ['a b c d E*', 'NEW*'])
})

test('they close together, and what would be lost stays', () => {
  tabOf('c').unsaved = true
  tabOf('d').runs = true
  show('b')
  pick('d', shift)
  closeAll('d')
  assert.deepEqual(now(), ['a C D* e'])
  assert.equal(layout.dialog, null)
  assert.equal(app.said.length, 1)
  assert.equal(app.said[0][1], 'hint')
  assert.match(app.said[0][0], /2/)
})

test('one alone asks, and its neighbour comes into view', () => {
  tabOf('e').unsaved = true
  closeAll('e')
  assert.deepEqual(layout.dialog, { name: 'unsaved', tab: 'e' })
  closeAll('d')
  assert.deepEqual(now(), ['a b c E*'])
  show('b')
  closeAll('b')
  assert.deepEqual(now(), ['a C* e'])
})

test('one of several closes alone, and the others stay chosen', () => {
  show('b')
  pick('d', shift)
  remove('d')
  assert.deepEqual(now(), ['a B* C e'])
})

test('the others are those that are not chosen', () => {
  show('b')
  pick('d', ctrl)
  tabOf('a').unsaved = true
  closeOthers('d')
  assert.deepEqual(now(), ['a B D*'])
  assert.equal(app.said.length, 1)
  closeOthers('a')
  assert.deepEqual(now(), ['A*'])
})

test('those that closed together come back to their places one by one', () => {
  show('b')
  pick('d', shift)
  closeAll('d')
  assert.deepEqual(now(), ['a E*'])
  reopen()
  assert.deepEqual(now(), ['a D* e'])
  reopen()
  reopen()
  assert.deepEqual(now(), ['a B* c d e'])
})

test('several that come from another window stand together, with the held one in front', () => {
  bring([chat('f'), chat('a'), chat('g')], { pane: layout.focus, before: 'c' }, { held: 1 })
  assert.deepEqual(now(), ['b F A* G c d e'])
  // Two that show the same are one here.
  bring([chat('h'), chat('h')], { pane: layout.focus }, { held: 1 })
  assert.deepEqual(now(), ['b f a g c d e H*'])
})

test('in a small window, the row has the tabs of all panes', () => {
  splitWith('e', 'right')
  layout.size = { w: 500, h: 300 }
  assert.equal(shown.value.leaves.length, 1)
  show('c')
  pick('e', shift)
  assert.deepEqual(chosenIn(shown.value.leaves[0].leaf), ['c', 'd', 'e'])
  assert.deepEqual(allWith('c'), ['c', 'd', 'e'])
  closeAll('c')
  assert.deepEqual(now(), ['a B*'])
})

test('the choice is not kept in the settings', () => {
  show('b')
  pick('d', shift)
  const text = JSON.stringify(pack(layout.root, (id) => tabOf(id).at))
  assert.doesNotMatch(text, /chosen|anchor/)
})

test('a new chat belongs to the project of the tab in view', () => {
  open({ pane: 'files', folder: '/x', path: '' })
  open({ pane: 'new' })
  assert.equal(layout.tabs.at(-1).at.folder, '/x')
  remove(layout.active)
  show('c')
  open({ pane: 'new' })
  assert.equal(layout.tabs.at(-1).at.folder, '/c')
  // The settings belong to no project. Then it is that of the chat beside them.
  remove(layout.active)
  splitWith('b', 'right')
  open({ pane: 'settings' })
  show('d')
  layout.focus = leaves(layout.root)[1].id
  open({ pane: 'new' })
  assert.equal(layout.tabs.at(-1).at.folder, '/d')
})

test('a choice that ended does not come back with one of its tabs', () => {
  const chosen = () => leaves(layout.root).map((pane) => chosenIn(pane).join(''))
  show('b')
  pick('d', shift)
  step(1)
  step(-1)
  assert.deepEqual(chosen(), ['d'])
  // The model shows something in this pane while the person is in the other one.
  splitWith('e', 'right')
  show('b')
  pick('d', shift)
  layout.focus = leaves(layout.root)[1].id
  showFor('e', chat('a'))
  assert.deepEqual(chosen(), ['a', 'e'])
  remove('a')
  assert.deepEqual(chosen(), ['b', 'e'])
})

test('a choice ends when something new comes in front of it', () => {
  splitWith('e', 'right')
  layout.size = { w: 4000, h: 800 }
  fill('fg')
  splitWith('g', 'right')
  assert.deepEqual(now(), ['a b c D*', 'e F*', 'G*'])
  show('e')
  pick('f', shift)
  assert.deepEqual(now(), ['a b c D*', 'E F*', 'G*'])
  // A click into the page of the third pane.
  layout.focus = leaves(layout.root)[2].id
  showFor('a', { pane: 'settings' })
  assert.deepEqual(now(), ['a b c D*', 'e f SETTINGS*', 'G*'])
  remove(leaves(layout.root)[1].active)
  assert.deepEqual(now(), ['a b c D*', 'e F*', 'G*'])
})

test('one place further is in the same pane, also in a small window', () => {
  splitWith('e', 'right')
  show('c')
  layout.size = { w: 500, h: 300 }
  moveTab(1)
  assert.deepEqual(now(), ['a b d C*', 'E*'])
  moveTab(1)
  assert.deepEqual(now(), ['a b D*', 'e C*'])
})

test('what goes on in a tab from another window is taken over, also behind another tab', () => {
  bring([chat('h'), { pane: 'shell', id: 1 }], { pane: layout.focus })
  assert.deepEqual(layout.tabs.slice(-2).map(({ begins }) => begins), [false, true])
})

test('something new behind the shown tab leaves the choice', () => {
  splitWith('e', 'right')
  show('b')
  pick('d', shift)
  showFor('e', { pane: 'files', folder: '/x', path: '' })
  assert.deepEqual(now(), ['a B C D* files', 'E*'])
})

test('the same tab twice takes away nothing else', () => {
  remove(['b', 'b'])
  assert.deepEqual(now(), ['a c d E*'])
})

test('put without a place adds them at the end', () => {
  put(['a', 'c'], { pane: layout.focus })
  assert.deepEqual(now(), ['b d e a C*'])
})
