import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { beforeEach, test } from 'node:test'
import { createDocumentGraph, createEditor } from '@open-pencil/core'
import { reactive } from 'vue'
import { runSteps } from '../src/canvas/steps.js'

// The way of a comment into the message box, to the chat, and of the answer back. The engine, its state, the panes and the
// open designs are stand-ins: a chat only keeps what it was sent.
const stand = {
  'engine.js': 'export const ask = (...all) => app.ask(...all); export const on = (name, hear) => ((app.hear[name] = hear), () => {}); export const translateWith = () => {}',
  'store.js': 'export const state = app.state',
  'serve.js': 'export const sessions = app.sessions',
  'layout/layout.js': 'export const isIn = () => true; export const chatIn = () => ""; export const isSeen = (at) => app.seen.has(at.pane); export const open = (at) => app.opened.push(at.pane)',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const app = (globalThis.app = { hear: {}, seen: new Set(), opened: [], sessions: new Map(), state: reactive({ cards: {}, chats: {}, settings: { values: {} } }) })
globalThis.BroadcastChannel = class {
  postMessage() {}
}
const { add, boardOf, give, isLeft, reply } = await import('../src/comments/board.js')
const { backIn, copyOf, progressOf, sendBox, serveBox, went } = await import('../src/comments/sent.js')
const { drafts, piece, toText } = await import('../src/pieces.js')
const { fromText } = await import('../src/chat/said.js')
const canvas = await import('../src/canvas/comments.js')

let said
app.ask = async (_, what) => what === 'open' && { card: app.state.cards.c, items: said, queue: [] }
const make = (picked, note) => piece({ kind: 'element', title: 'h1', text: 'x', note })
const to = { chat: 'c', folder: '' }
const notes = (box = 'c') => (drafts[box]?.pieces ?? []).map(({ note }) => note)
const words = ({ entries }) => entries.map(({ text }) => text)

let board
let thread
beforeEach(() => {
  said = []
  for (const box of Object.keys(drafts)) delete drafts[box]
  app.state.cards = { c: { id: 'c', kind: 'main', state: 'idle', model: 'm', title: 'Chat' } }
  board = boardOf(crypto.randomUUID())
  thread = add(board, { name: 'h1', picked: [{ selector: 'h1', tag: 'h1' }], at: {} }, 'A')
})
const say = async (text) => {
  reply(thread, text)
  await give(board, thread, make, to)
}
/** Sends what is in the box, as Room.vue does, but does not empty the box. */
function send() {
  const pieces = copyOf(drafts.c.pieces)
  const text = toText({ text: '', pieces })
  said.push({ what: { said: { text } } })
  app.state.cards.c.state = 'writing'
  went('c', pieces)
  return text
}
async function answer(text) {
  said.push({ what: { replied: { text, calls: [] } } })
  app.state.cards.c.state = 'idle'
  await app.hear['chat.card'](app.state.cards.c)
}

test('what is written while the chat works waits for the next message', async () => {
  await give(board, thread, make, to)
  send()
  drafts.c.pieces = []
  assert.equal(progressOf(thread.id).state, 'works')
  await say('B')
  await answer('Did A.')
  assert.deepEqual(words(thread), ['A', 'Did A.', 'B'])
  assert.deepEqual(notes(), ['B'])
  await say('C')
  assert.deepEqual(notes(), ['B\nC'])
  drafts.c.pieces = []
  assert.ok(isLeft(thread), 'both can be put in again')
})

test('words that were changed in the box stay, also when more come', async () => {
  await say('B')
  drafts.c.pieces[0].note = 'A and B'
  await say('C')
  assert.deepEqual(notes(), ['A and B\nC'])
  assert.deepEqual(words(thread), ['A and B', 'C'])
  drafts.c.pieces[0].note = 'All'
  send()
  await answer('Did it.')
  assert.deepEqual(words(thread), ['All', 'Did it.'])
})

test('a reply that comes while the message is on its way is neither lost nor sent twice', async () => {
  await give(board, thread, make, to)
  const [before] = drafts.c.pieces
  const pieces = copyOf(drafts.c.pieces)
  await say('B')
  assert.notEqual(drafts.c.pieces[0], before, 'the message box sees that this is another one')
  said.push({ what: { said: { text: toText({ text: '', pieces }) } } })
  went('c', pieces)
  assert.deepEqual(notes(), ['B'])
  await answer('Did A.')
  assert.deepEqual(words(thread), ['A', 'Did A.', 'B'])
})

test('another program that answers is not taken for the person', async () => {
  Object.assign(app.state.cards.c, { model: '', guest: 'claude' })
  await give(board, thread, make, to)
  send()
  drafts.c.pieces = []
  await answer('Did A.')
  assert.equal(thread.entries[1].agent, 'Claude Code')
  assert.ok(!isLeft(thread))
})

test('a message that is taken back gives the comment back to its pin', async () => {
  await give(board, thread, make, to)
  const text = send()
  drafts.c.pieces = []
  await say('B')
  backIn('c', fromText(text).pieces)
  assert.deepEqual(notes(), ['A\nB'])
  drafts.c.pieces = []
  backIn('c', fromText(text).pieces)
  assert.equal(progressOf(thread.id).state, 'drafted')
  send()
  await answer('Did A.')
  assert.equal(words(thread)[1], 'Did A.')
})

test('the box of a chat that was deleted holds nothing any more', async () => {
  await give(board, thread, make, to)
  assert.equal(progressOf(thread.id).state, 'drafted')
  app.state.cards = {}
  assert.equal(progressOf(thread.id), null)
  assert.ok(isLeft(thread))
})

test('a new chat begins only where the person sees it', async () => {
  let begun = 0
  const end = serveBox('new', () => begun++)
  await give(board, thread, make, { chat: '', folder: '' })
  assert.equal(await sendBox('', ''), '')
  assert.equal(begun, 0)
  app.seen.add('new')
  await sendBox('', '')
  assert.equal(begun, 1)
  end()
})

test('words that the person has emptied in the row do not come back', async () => {
  await give(board, thread, make, to)
  drafts.c.pieces[0].note = ''
  await say('B')
  assert.deepEqual(notes(), ['B'])
  await say('C')
  assert.deepEqual(notes(), ['B\nC'])
  assert.deepEqual(words(thread), ['A', 'B', 'C'])
})

test('a message that is taken back does not say twice what went to another chat', async () => {
  await give(board, thread, make, to)
  const text = send()
  drafts.c.pieces = []
  app.state.cards.d = { id: 'd', kind: 'main', state: 'idle', model: 'm', title: 'Other' }
  reply(thread, 'B')
  await give(board, thread, make, { chat: 'd', folder: '' })
  assert.deepEqual(notes('d'), ['A\nB'])
  backIn('c', fromText(text).pieces)
  assert.deepEqual(notes('d'), ['A\nB'])
})

test('it is the same way on the canvas', async () => {
  const editor = createEditor({ graph: createDocumentGraph('design', 'light') })
  runSteps(editor, [{ do: 'add', type: 'frame', name: 'Card', x: 0, y: 0, width: 300, height: 200 }], 'x')
  const card = [...editor.graph.nodes.values()].find(({ name }) => name === 'Card')
  const session = { editor, key: 'k', path: 'a.fig', folder: '', threads: [], keepThreads: (threads) => (session.threads = threads) }
  app.sessions.set('k', session)
  const id = canvas.add(session, card, [card.id], { x: 1, y: 1 }, 'A')
  const entries = () => [session.threads[0], ...session.threads[0].replies].filter((one) => !one.deleted).map((one) => one.text)
  await canvas.collect(session, 'c', [id])
  send()
  drafts.c.pieces = []
  canvas.reply(session, id, 'B')
  await canvas.collect(session, 'c', [id])
  await answer('Did A.')
  assert.deepEqual(entries(), ['A', 'Did A.', 'B'])
  canvas.reply(session, id, 'C')
  await canvas.collect(session, 'c', [id])
  assert.deepEqual(notes(), ['B\nC'])
  drafts.c.pieces[0].note = 'Both'
  send()
  await answer('Did both.')
  assert.deepEqual(entries(), ['A', 'Did A.', 'Both', 'Did both.'])
  // The file comes anew from the disk, without the comment, while a changed row waits.
  drafts.c.pieces = []
  canvas.reply(session, id, 'D')
  await canvas.collect(session, 'c', [id])
  drafts.c.pieces[0].note = 'E'
  session.threads = []
  send()
  await answer('Did E.')
  app.sessions.clear()
})
