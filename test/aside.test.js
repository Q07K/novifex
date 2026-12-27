import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { beforeEach, test } from 'node:test'
import { nextTick, reactive } from 'vue'

// Questions beside a chat: where their tab goes, what brings it back, and what marks it. The engine, the program around
// the page and the keyboard are stand-ins.
const stand = {
  'engine.js': 'export const on = (name, hear) => ((app.hear[name] ??= []).push(hear), () => {}); export const ask = async () => {}; export const translateWith = () => {}',
  'store.js': 'export const state = app.state; export const foldersIn = (cards) => [...new Set(Object.values(cards).map((card) => card.folder).filter(Boolean))]; export const notice = () => {}; export const readSettings = async () => {}; export const saveSettings = async () => {}',
  'host.js': 'export const inApp = false; export const beforeClose = new Set(); export const closeWindow = async () => {}; export const keepPage = async () => {}; export const callAttention = () => {}',
  'panes.js': "export const panes = Object.fromEntries(['chat', 'side', 'review', 'new', 'settings'].map((name) => [name, { title: () => name }])); export const nameOf = ({ pane }) => ({ project: '', title: pane, name: pane })",
  'keyboard.js': 'export const enter = (id) => (app.keyboard = id); export const forgetPlace = () => {}; export const isFree = () => false; export const rememberPlace = (id, place) => app.places.set(id, place); export const watchKeyboard = () => {}',
  'travel.js': 'export const tearOff = () => {}',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const app = (globalThis.app = { hear: {}, places: new Map(), state: reactive({ cards: {}, chats: {}, asks: {}, ready: true, settings: { values: {} } }) })
globalThis.location = { search: '' }
globalThis.localStorage = { getItem: () => null, setItem() {} }
globalThis.document = { hasFocus: () => true, getElementById: () => null, title: '' }
globalThis.addEventListener = () => {}
globalThis.BroadcastChannel = class {
  postMessage() {}
}
const { close, closeTogether, isRead, layout, open, openAside, openToWrite, put, remove, reopen, show, showFor, tabOf, written } = await import('../src/layout/layout.js')
const { leaf, leaves, place } = await import('../src/layout/tree.js')
const { ended } = await import('../src/layout/attention.js')
const { draftOf, drafts } = await import('../src/pieces.js')

const tell = (name, value) => app.hear[name].forEach((hear) => hear(value))
const card = (id, more) => ({ id, title: id, kind: 'main', state: 'idle', changed: 1, ...more })
/** What stands in the panes, from left to right. The tab in front has a star. */
const now = () => leaves(layout.root).map(({ tabs, active }) => tabs.map((id) => `${tabOf(id).at.pane}${id === active ? '*' : ''}`).join(' '))
const at = (pane) => layout.tabs.find((tab) => tab.at.pane === pane)?.at
const idOf = (pane) => layout.tabs.find((tab) => tab.at.pane === pane)?.id
const widths = () => place(layout.root, { x: 0, y: 0, ...layout.size }).leaves.map(({ box }) => box.w)

beforeEach(() => {
  for (const { id } of [...layout.tabs]) remove(id)
  // Closed tabs of chats that are gone do not come back.
  app.state.cards = {}
  reopen()
  Object.assign(layout, { root: leaf(), size: { w: 1200, h: 800 } })
  app.state.cards = { a: card('a'), b: card('b'), q: card('q', { kind: 'side', parent: 'a' }) }
  for (const box of Object.keys(drafts)) delete drafts[box]
  open({ pane: 'chat', chat: 'a' })
})

test('they open next to their chat, which keeps its width, and get the keyboard', () => {
  openAside({ chat: 'a' })
  assert.deepEqual(now(), ['chat*', 'side*'])
  assert.deepEqual(widths(), [760, 440])
  assert.equal(app.keyboard, idOf('side'))
  assert.equal(layout.active, idOf('side'))
})

test('whoever comes to write gets the box, not the button that was used there last', () => {
  openAside({ chat: 'a' })
  app.places.set(idOf('side'), 'a button').set(idOf('chat'), 'a button')
  open({ pane: 'chat', chat: 'a' })
  assert.equal(app.places.get(idOf('chat')), 'a button')
  openToWrite({ pane: 'chat', chat: 'a' })
  assert.equal(app.keyboard, idOf('chat'))
  assert.equal(app.places.get(idOf('chat')), null)
  openAside({ chat: 'a' })
  assert.equal(app.keyboard, idOf('side'))
  assert.equal(app.places.get(idOf('side')), null)
})

test('where the chat could not keep its width, they are the next tab in its pane', () => {
  layout.size = { w: 960, h: 800 }
  open({ pane: 'review', chat: 'a' })
  openAside({ chat: 'a' })
  assert.deepEqual(now(), ['chat side* review'])
})

test('a pane that is there already takes them, wherever the person is', () => {
  open({ pane: 'review', chat: 'a' }, { where: 'side' })
  show(idOf('review'))
  openAside({ chat: 'a' })
  assert.deepEqual(now(), ['chat*', 'review side*'])
})

test('asked again, the one tab of the chat comes forward with what it shows', () => {
  openAside({ chat: 'a', side: 'q' })
  put(idOf('side'), { pane: leaves(layout.root)[0].id, before: idOf('chat') })
  show(idOf('chat'))
  openAside({ chat: 'a' })
  assert.deepEqual(now(), ['side* chat'])
  assert.equal(at('side').side, 'q')
  open({ pane: 'chat', chat: 'b' })
  openAside({ chat: 'b' })
  assert.equal(layout.tabs.filter((tab) => tab.at.pane === 'side').length, 2)
})

test('closing them loses nothing', () => {
  openAside({ chat: 'a', side: 'q' })
  close(idOf('side'))
  assert.deepEqual(now(), ['chat*'])
  reopen()
  assert.equal(at('side').side, 'q')
  // Their pane went with them, but they belong beside the chat and not over it.
  assert.deepEqual(now(), ['chat*', 'side*'])
  close(idOf('side'))
  openAside({ chat: 'a' })
  assert.equal(at('side').side, 'q')
})

test('they go with their chat, and a question that was removed leaves an empty tab', () => {
  openAside({ chat: 'a', side: 'q' })
  delete app.state.cards.q
  tell('chat.removed', { chat: 'q' })
  assert.equal(at('side').side, '')
  delete app.state.cards.a
  tell('chat.removed', { chat: 'a' })
  assert.deepEqual(layout.tabs, [])
})

test('a question that is not sent marks the tab', () => {
  openAside({ chat: 'a', side: 'q' })
  assert.equal(written(at('side')), false)
  draftOf('side-a').text = 'Why?'
  assert.equal(written(at('side')), true)
  assert.equal(written(at('chat')), false)
})

test('an answer that comes while nobody sees it marks the tab until somebody looks', async () => {
  const say = (state) => tell('chat.card', (app.state.cards.q = card('q', { kind: 'side', parent: 'a', state })))
  openAside({ chat: 'a', side: 'q' })
  say('writing')
  say('idle')
  assert.equal(ended.q, undefined)
  layout.size = { w: 500, h: 800 }
  show(idOf('chat'))
  say('writing')
  say('idle')
  assert.equal(ended.q, true)
  show(idOf('side'))
  await nextTick()
  assert.equal(ended.q, undefined)
})

test('the chat leaves a question to the tab beside it only while that can be seen', () => {
  assert.equal(isRead('q'), false)
  openAside({ chat: 'a', side: 'q' })
  assert.equal(isRead('q'), true)
  layout.size = { w: 500, h: 800 }
  show(idOf('chat'))
  assert.equal(isRead('q'), false)
})

test('they come out from behind the list, also when their tab is there already', () => {
  openAside({ chat: 'a', side: 'q' })
  layout.over = true
  openAside({ chat: 'a' })
  assert.equal(layout.over, false)
})

test('what was opened again in another way does not come back twice', () => {
  open({ pane: 'chat', chat: 'b' })
  openAside({ chat: 'a', side: 'q' })
  close(layout.tabs.find((tab) => tab.at.chat === 'b').id)
  close(idOf('side'))
  openAside({ chat: 'a', side: 'q2' })
  reopen()
  assert.equal(at('side').side, 'q2')
  assert.ok(layout.tabs.some((tab) => tab.at.chat === 'b'))
})

test('what the model opens covers neither the chat nor what the person uses', () => {
  const talk = () => layout.tabs.find((tab) => tab.at.chat === 'a' && tab.at.pane === 'chat').id
  assert.equal(showFor('a', { pane: 'settings' }), true)
  assert.deepEqual(now(), ['chat*', 'settings*'])
  // The person works next to the chat now.
  open({ pane: 'review', chat: 'b' }, { where: 'side' })
  show(idOf('review'))
  assert.equal(showFor('a', { pane: 'settings' }), false)
  assert.deepEqual(now(), ['chat*', 'settings review*'])
  show(talk())
  assert.equal(showFor('a', { pane: 'settings' }), true)
  assert.deepEqual(now(), ['chat*', 'settings* review'])
})

test('in a small window, what the model opens waits behind the chat and begins all the same', () => {
  layout.size = { w: 500, h: 300 }
  assert.equal(showFor('a', { pane: 'settings' }), false)
  assert.deepEqual(now(), ['chat* settings'])
  assert.equal(layout.active, idOf('chat'))
  assert.equal(tabOf(idOf('settings')).begins, true)
})

test('tabs that go together come back to where they were', () => {
  open({ pane: 'review', chat: 'a' })
  open({ pane: 'settings' })
  open({ pane: 'chat', chat: 'b' })
  show(idOf('review'))
  const before = now()
  const its = () => layout.tabs.filter((tab) => tab.at.chat === 'a').map((tab) => tab.id)
  const back = closeTogether(its())
  assert.deepEqual(now(), ['settings* chat'])
  back()
  assert.deepEqual(now(), before)
  // The person went somewhere else meanwhile, opened one of them again, and the chat of a tab may be gone.
  const again = closeTogether(its())
  open({ pane: 'review', chat: 'a' })
  again()
  assert.equal(layout.tabs.length, 4)
  const last = closeTogether(its())
  delete app.state.cards.a
  last()
  assert.equal(layout.tabs.length, 2)
})

test('a pane that went with its tabs comes back, and the person stays where they are', () => {
  open({ pane: 'review', chat: 'a' })
  put(idOf('review'), { pane: layout.focus, side: 'right' })
  open({ pane: 'chat', chat: 'b' })
  open({ pane: 'settings' })
  put(idOf('settings'), { pane: layout.focus, side: 'bottom' })
  show(idOf('settings'))
  layout.root.at = 0.3
  const [before, sizes] = [now(), widths()]
  const its = () => layout.tabs.filter((tab) => tab.at.chat === 'a').map((tab) => tab.id)
  const back = closeTogether(its())
  assert.deepEqual(now(), ['chat*', 'settings*'])
  back()
  assert.deepEqual(now(), before)
  assert.deepEqual(widths(), sizes)
  assert.equal(layout.active, idOf('settings'))
  // The person made another pane meanwhile. Then what has no pane any more goes behind the tab in use.
  const again = closeTogether(its())
  open({ pane: 'new' })
  put(idOf('new'), { pane: layout.focus, side: 'left' })
  again()
  assert.deepEqual(now(), ['chat chat*', 'new*', 'settings* review'])
})

test('two that went one after the other come back in any order', () => {
  open({ pane: 'review', chat: 'a' })
  put(idOf('review'), { pane: layout.focus, side: 'right' })
  open({ pane: 'settings' })
  put(idOf('settings'), { pane: layout.focus, side: 'bottom' })
  const before = now()
  for (const turn of [(ways) => ways, (ways) => ways.reverse()]) {
    const ways = ['review', 'settings'].map((pane) => closeTogether([idOf(pane)]))
    assert.deepEqual(now(), ['chat*'])
    for (const back of turn(ways)) back()
    assert.deepEqual(now(), before)
  }
  // A line that the person moved meanwhile stays where it is now.
  const back = closeTogether([idOf('settings')])
  layout.root.at = 0.7
  back()
  assert.deepEqual([now(), layout.root.at], [before, 0.7])
  // Also if it goes away with the pane.
  const last = ['settings', 'review'].map((pane) => closeTogether([idOf(pane)]))
  for (const back of last) back()
  assert.deepEqual([now(), layout.root.at], [before, 0.7])
})
