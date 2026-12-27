import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { reactive } from 'vue'

// Which tools a chat gets for what is open in its window. The engine, the program around the page, the pages and the
// terminals are stand-ins.
const stand = {
  'engine.js': 'export const on = () => () => {}; export const ask = async () => {}; export const translateWith = () => {}',
  'store.js': 'export const state = app.state; export const foldersIn = (cards) => [...new Set(Object.values(cards).map((card) => card.folder).filter(Boolean))]; export const notice = () => {}; export const readSettings = async () => {}; export const saveSettings = async () => {}',
  'host.js': 'export const inApp = false; export const beforeClose = new Set(); export const closeWindow = async () => {}; export const keepPage = async () => {}; export const callAttention = () => {}',
  'panes.js': "export const panes = Object.fromEntries(['chat', 'browser'].map((name) => [name, { title: () => name }]))",
  'keyboard.js': 'export const enter = () => {}; export const forgetPlace = () => {}; export const isFree = () => false; export const rememberPlace = () => {}; export const watchKeyboard = () => {}',
  'travel.js': 'export const tearOff = () => {}',
  'pages.js': 'export const openPages = () => app.pages',
  'serve.js': 'export const isModels = () => false; export const terminalsOf = () => app.terminals',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const app = (globalThis.app = { pages: [], terminals: [], state: reactive({ cards: {}, chats: {}, asks: {}, ready: true, settings: { values: {} } }) })
globalThis.location = { search: '' }
globalThis.localStorage = { getItem: () => null, setItem() {} }
globalThis.document = { hasFocus: () => true, getElementById: () => null, title: '' }
globalThis.addEventListener = () => {}
globalThis.BroadcastChannel = class {
  postMessage() {}
}
const { layout, open, remove } = await import('../src/layout/layout.js')
const { aroundOf, toolsFor } = await import('../src/layout/around.js')
app.state.cards = { a: { id: 'a', kind: 'main', folder: 'C:\\a' }, b: { id: 'b', kind: 'main', folder: 'C:\\b' } }
const tools = (chat, folder) => toolsFor(aroundOf(chat, folder))

test('an older chat gets the tools of a browser that is open beside it, also before there is a page in it', () => {
  open({ pane: 'chat', chat: 'a' })
  assert.deepEqual(tools('a', 'C:\\a'), [])
  open({ pane: 'browser', chat: 'a' })
  assert.deepEqual(tools('a', 'C:\\a'), ['browser'])
  assert.deepEqual(aroundOf('a', 'C:\\a').pages, [], 'there is nothing to say about it')
  assert.deepEqual(tools('b', 'C:\\b'), [], 'a chat in another window')
  remove(layout.tabs.find(({ at }) => at.pane === 'browser').id)
  assert.deepEqual(tools('a', 'C:\\a'), [])
})

test('pages and terminals bring theirs', () => {
  app.pages = [{ tab: 1, address: 'https://example.com/' }]
  app.terminals = [{ number: 1 }]
  assert.deepEqual(tools('a', 'C:\\a'), ['browser', 'panes'])
})
