import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { test } from 'node:test'

// A project that is deleted has tabs in several windows. Each window has these modules once: a number in their address keeps them apart.
const stand = {
  '../layout/layout.js': 'const mine = app[new URL(import.meta.url).hash.slice(1)]; export const layout = mine.layout; export const fine = ({ pane, chat }) => pane !== "chat" || Boolean(chat); export const closeTogether = mine.closeTogether',
  '../store.js': 'export const state = app[new URL(import.meta.url).hash.slice(1)].state',
}
registerHooks({
  resolve(name, context, next) {
    const window = /leaving\.js\?(\w+)/.exec(context.parentURL)?.[1]
    return window && stand[name] ? { url: `data:text/javascript,${encodeURIComponent(stand[name])}#${window}`, shortCircuit: true } : next(name, context)
  },
})
const all = new Set()
globalThis.BroadcastChannel = class {
  constructor() {
    all.add(this)
  }
  postMessage(data) {
    for (const other of all) if (other !== this) queueMicrotask(() => other.onmessage({ data: structuredClone(data) }))
  }
}
const cards = () => ({ a: { id: 'a', folder: '/shop' }, b: { id: 'b', folder: '/blog' } })
const makeWindow = (tabs) => {
  const mine = {
    layout: { tabs },
    state: { cards: cards() },
    closeTogether(ids) {
      const gone = mine.layout.tabs.filter(({ id }) => ids.includes(id))
      mine.layout.tabs = mine.layout.tabs.filter(({ id }) => !ids.includes(id))
      return () => mine.layout.tabs.push(...gone.filter(({ at }) => !at.chat || mine.state.cards[at.chat]))
    },
  }
  return mine
}
globalThis.app = {
  one: makeWindow([{ id: 1, at: { pane: 'chat', chat: 'a' } }, { id: 2, at: { pane: 'chat', chat: 'b' } }]),
  two: makeWindow([{ id: 3, at: { pane: 'chat', chat: 'a' }, unsaved: true }, { id: 4, at: { pane: 'terminal', folder: '/shop' }, runs: true }, { id: 5, at: { pane: 'files', folder: '/shop' } }, { id: 6, at: { pane: 'browser', chat: 'a' }, unsaved: true }, { id: 7, at: { pane: 'chat', chat: 'b' } }]),
  three: makeWindow([{ id: 8, at: { pane: 'chat', chat: 'b' } }]),
}
const { closeEverywhere, countHere, countThere } = await import('../src/projects/leaving.js?one')
await import('../src/projects/leaving.js?two')
await import('../src/projects/leaving.js?three')
const ids = (name) => app[name].layout.tabs.map(({ id }) => id)
const soon = () => new Promise((done) => setTimeout(done, 5))

test('the question counts the tabs of all windows', async () => {
  assert.deepEqual(countHere('/shop'), { going: 1, staying: 0, losing: 0 })
  const heard = []
  const end = countThere('/shop', (counts) => heard.push(counts))
  await soon()
  assert.deepEqual(heard, [{ going: 2, staying: 2, losing: 1 }, { going: 0, staying: 0, losing: 0 }])
  end()
})

test('the tabs close in every window, and come back when their chats have', async () => {
  const openAgain = closeEverywhere('/shop')
  await soon()
  assert.deepEqual([ids('one'), ids('two'), ids('three')], [[2], [4, 6, 7], [8]])
  // The chat goes. A page that stays open forgets it.
  for (const name of ['one', 'two', 'three']) delete app[name].state.cards.a
  delete app.two.layout.tabs.find(({ id }) => id === 6).at.chat
  app.one.state.cards = cards()
  openAgain(['a'])
  assert.deepEqual(ids('one'), [2, 1])
  await soon()
  // The other window has not heard of the chat yet.
  assert.deepEqual(ids('two'), [4, 6, 7])
  app.two.state.cards = cards()
  await new Promise((done) => setTimeout(done, 80))
  assert.deepEqual(ids('two'), [4, 6, 7, 3, 5])
  assert.equal(app.two.layout.tabs.find(({ id }) => id === 6).at.chat, 'a')
})

test('if a chat could not go, the other window still brings back the rest with the undo', async () => {
  const back = async (openAgain, chats) => (openAgain(chats), await new Promise((done) => setTimeout(done, 80)))
  const openAgain = closeEverywhere('/shop')
  await soon()
  for (const name of ['one', 'two', 'three']) delete app[name].state.cards.a
  await back(openAgain, [])
  assert.ok(!ids('two').includes(3))
  for (const name of ['one', 'two', 'three']) app[name].state.cards = cards()
  await back(openAgain, ['a'])
  assert.ok(ids('two').includes(3))
})
