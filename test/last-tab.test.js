import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { test } from 'node:test'
import { reactive } from 'vue'

// A window that was torn off closes with its last tab. But when a project is deleted, the way back is in that window, so it stays.
const stand = {
  'engine.js': 'export const on = () => () => {}; export const ask = async () => {}; export const translateWith = () => {}',
  'store.js': 'export const foldersIn = (cards) => [...new Set(Object.values(cards).map((card) => card.folder).filter(Boolean))]; export const state = app.state; export const notice = () => {}; export const readSettings = async () => {}; export const saveSettings = async () => {}',
  'host.js': 'export const inApp = false; export const beforeClose = new Set(); export const closeWindow = async () => { app.closed = true }; export const keepPage = async () => {}; export const callAttention = () => {}',
  'panes.js': "export const panes = { chat: { title: () => 'chat' }, new: { title: () => 'new' } }; export const nameOf = ({ pane }) => ({ project: '', title: pane, name: pane, full: pane })",
  'keyboard.js': 'export const enter = () => {}; export const forgetPlace = () => {}; export const isFree = () => false; export const rememberPlace = () => {}; export const watchKeyboard = () => {}',
  'travel.js': 'export const tearOff = () => {}',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const card = (id, folder) => ({ id, title: id, kind: 'main', state: 'idle', changed: 1, folder })
const app = (globalThis.app = { closed: false, state: reactive({ cards: { a: card('a', '/shop'), b: card('b', '/blog') }, chats: {}, asks: {}, ready: true, settings: { values: {} } }) })
globalThis.location = { search: '?at=%7B%22pane%22%3A%22chat%22%2C%22chat%22%3A%22a%22%7D' }
globalThis.localStorage = { getItem: () => null, setItem() {} }
globalThis.document = { hasFocus: () => true, getElementById: () => null, title: '' }
globalThis.addEventListener = () => {}
globalThis.BroadcastChannel = class {
  postMessage() {}
}
const { closeTogether, first, layout, open } = await import('../src/layout/layout.js')
const now = () => layout.tabs.map(({ at }) => [at.pane, at.chat ?? at.folder].join(' '))

test('it shows a page for another project until the tabs come back', () => {
  assert.equal(first, false)
  open({ pane: 'chat', chat: 'a' })
  const back = closeTogether(layout.tabs.map(({ id }) => id))
  assert.deepEqual([now(), app.closed], [['new /blog'], false])
  back()
  assert.deepEqual(now(), ['chat a'])
})

test('no such page stays after two projects went, whichever comes back first', () => {
  const cards = { ...app.state.cards, c: card('c', '/docs') }
  const folderOf = ({ folder, chat }) => folder ?? cards[chat].folder
  // As in the app: the chats go with their project, and come back before its tabs.
  const leave = (folder) => {
    const back = closeTogether(layout.tabs.filter(({ at }) => folderOf(at) === folder).map(({ id }) => id))
    const its = Object.values(cards).filter((one) => one.folder === folder)
    for (const { id } of its) delete app.state.cards[id]
    return () => {
      for (const one of its) app.state.cards[one.id] = one
      back()
    }
  }
  for (const turn of [(ways) => ways, (ways) => ways.reverse()]) {
    app.state.cards = { ...cards }
    const ways = [leave('/shop'), leave('/blog')]
    assert.deepEqual(now(), ['new /docs'])
    for (const back of turn(ways)) back()
    assert.deepEqual(now(), ['chat a'])
  }
})

test('a chat that the person began there meanwhile stays', () => {
  app.state.cards = { a: card('a', '/shop'), b: card('b', '/blog') }
  const back = closeTogether(layout.tabs.map(({ id }) => id))
  assert.deepEqual(now(), ['new /blog'])
  app.state.cards.n = card('n', '/blog')
  // As NewChat.vue does it.
  open({ pane: 'chat', chat: 'n' }, { where: 'here' })
  assert.deepEqual(now(), ['chat n'])
  back()
  assert.deepEqual(now().sort(), ['chat a', 'chat n'])
})
