// What the windows know about the chats. The engine is the source; this only follows its events.
import { effectScope, reactive, watch } from 'vue'
import { ask, connect, hello, on } from './engine.js'

export const state = reactive({
  ready: false,
  /** Why nothing works, in words for the person, or ''. */
  broken: '',
  /** Every chat by id: Card of wire/src/chat.rs. */
  cards: {},
  /** Opened chats by id: View of wire/src/chat.rs, plus `output` {call: text} of running commands. */
  chats: {},
  /** Open questions by id, also of chats that are not opened. */
  asks: {},
  /** What the person may want to say next, by chat, until the chat goes on. */
  suggestions: {},
  /** Messages for the person that belong to no chat: {id, text, kind, act}, see `notice`. */
  notices: [],
  /** The person's settings: {values, from, problems, used_in, file}. */
  settings: { values: {}, from: {}, problems: [] },
})

const holders = new Map()
let count = 0

/**
 * kind: a "problem" or, if the person has to do something, a "question". They stay until they are closed. What is "done"
 * and a "hint" go away by themselves. An "undo" is done, too, but stays until it is closed. `until()` says that the reason
 * is gone, and then the message goes as well. `act`: {label, run} of a button in it.
 */
export function notice(text, kind = 'problem', { until, act } = {}) {
  const id = ++count
  state.notices.push({ id, text: fromEngine(text), kind, act })
  // A scope of its own, because the pane that says this may go away before.
  if (until) effectScope(true).run(() => watch(() => until() || !state.notices.some((n) => n.id === id), () => dropNotice(id), { once: true }))
  if (['done', 'hint'].includes(kind)) setTimeout(leave, act ? 15_000 : 5000, id)
}

/** A message that nobody could see, because another program was in front, waits for the person. */
function leave(id) {
  if (document.hasFocus()) dropNotice(id)
  else addEventListener('focus', () => setTimeout(leave, 5000, id), { once: true })
}

export function dropNotice(id) {
  state.notices = state.notices.filter((n) => n.id !== id)
}

/** Runs `work` and shows its error as a notice. Returns undefined then. */
export async function attempt(work) {
  try {
    return await work()
  } catch (error) {
    // The app itself refuses with plain words.
    notice(error.message ?? error)
  }
}

function show(view) {
  // The pane may be gone before the answer comes.
  if (!holders.has(view.card.id)) return
  state.chats[view.card.id] = { ...view, output: state.chats[view.card.id]?.output ?? {} }
  // Not in the list of chats, so its card is only known while a pane shows it.
  if (view.card.kind === 'test') state.cards[view.card.id] = view.card
  for (const question of view.asks) state.asks[question.id] = question
}

/** A pane that shows a chat holds it. Call the returned function when the pane goes away. */
export function hold(chat) {
  holders.set(chat, (holders.get(chat) ?? 0) + 1)
  const ready = ask('chat', 'open', { chat }, show)
  const release = () => {
    const left = holders.get(chat) - 1
    if (left > 0) return void holders.set(chat, left)
    holders.delete(chat)
    delete state.chats[chat]
    if (state.cards[chat]?.kind === 'test') delete state.cards[chat]
  }
  return { ready, release }
}

/** The folders of all chats, those of the newest first. Those that an evaluation made for itself are no places to work in. */
export const foldersIn = (cards) => [...new Set(Object.values(cards).filter((card) => card.kind !== 'test').sort((a, b) => b.changed - a.changed).map((card) => card.copy_of ?? card.folder).filter(Boolean))]

export async function readSettings() {
  state.settings = await ask('settings', 'read', {})
}

/** Changes some keys of the person's settings; null removes a key. The other windows read them again. */
export async function saveSettings(values) {
  state.settings = await ask('settings', 'write', { scope: 'person', values })
  windows.postMessage('settings')
}
const windows = new BroadcastChannel('novifex-settings')
windows.onmessage = () => state.ready && readSettings().catch(() => {})

/** For each list of chats that is on its way, the chats that were deleted meanwhile. It may still have them. */
const late = new Set()
async function listChats(take) {
  const gone = new Set()
  late.add(gone)
  await ask('chat', 'list', undefined, (cards) => take(cards.filter(({ id }) => !gone.has(id)))).finally(() => late.delete(gone))
}

async function readAll() {
  await listChats((cards) => {
    state.cards = Object.fromEntries(cards.map((card) => [card.id, card]))
    state.asks = {}
  })
  await Promise.all([...holders.keys()].map((chat) => ask('chat', 'open', { chat }, show).catch(() => delete state.chats[chat])))
  // A shell without settings still shows the chats.
  await readSettings().catch((error) => (state.settings.problems = [error.message]))
}

/** Works on an opened chat, if it is opened. */
const within = (change) => (event) => {
  const view = state.chats[event.chat]
  if (view) change(view, event)
}

on('chat.card', (card) => {
  if (card.kind === 'test' && !holders.has(card.id)) return
  for (const gone of late) gone.delete(card.id)
  state.cards[card.id] = card
  if (state.chats[card.id]) state.chats[card.id].card = card
  if (card.state !== 'idle') delete state.suggestions[card.id]
})
// It is told only while the chat rests, and whatever goes on in the chat changes its card first.
on('chat.suggestion', ({ chat, text }) => (state.suggestions[chat] = text))
on('chat.removed', ({ chat }) => {
  for (const gone of late) gone.add(chat)
  delete state.cards[chat]
  delete state.chats[chat]
  delete state.suggestions[chat]
})
on('chat.view', show)
on('chat.item', within((view, { item }) => {
  view.items.push(item)
  view.lines = item.line + 1
  if (item.what.answered) delete view.output[item.what.answered.call]
}))
on('chat.draft', within((view, { kind, text }) => {
  if (kind === 'tool') view.draft.tools.push({ tool: text, path: '', lines: 0 })
  else view.draft[kind] += text
}))
on('chat.coming', within((view, { path, lines }) => Object.assign(view.draft.tools.at(-1), { path, lines })))
on('chat.draft_gone', within((view) => (view.draft = { text: '', thinking: '', tools: [] })))
on('chat.queue', within((view, { queue }) => (view.queue = queue)))
on('chat.meter', within((view, { meter }) => (view.meter = meter)))
// Why nothing comes from the model server, as the engine says it, or ''.
on('chat.trouble', within((view, { why }) => (view.trouble = why)))
on('chat.todo', within((view, { todo }) => (view.todo = todo)))
on('chat.output', within((view, { call, text }) => (view.output[call] = ((view.output[call] ?? '') + text).slice(-20000))))
on('chat.ask', (question) => {
  state.asks[question.id] = question
  state.chats[question.chat]?.asks.push(question)
})
on('chat.ask_gone', ({ chat, ask: id }) => {
  delete state.asks[id]
  const view = state.chats[chat]
  if (view) view.asks = view.asks.filter((question) => question.id !== id)
})
on('notice', ({ text }) => notice(text))
on('settings_changed', () => attempt(readSettings))
on('gap', () => attempt(readAll))
on('engine', async ({ again, why, ended }) => {
  if (!again) return void (state.broken = why)
  notice(ended || 'The engine was started again. Press "Continue" in the chats that were working.', 'question')
  await attempt(async () => {
    await hello()
    await readAll()
  })
})

/** What another program does with the chats on the screen comes as events, and so does a chat that it has started. */
async function follow() {
  const elsewhere = Object.values(state.cards).filter((card) => card.state === 'elsewhere')
  const chats = [...new Set([...holders.keys(), ...elsewhere.map((card) => card.id)])]
  if (!document.hidden) await ask('chat', 'follow', { chats }).catch(() => {})
  setTimeout(follow, 1500)
}

/** Nothing shows before `more` is done, too. */
export async function begin(more) {
  try {
    await connect()
    await Promise.all([readAll(), more()])
    state.ready = true
    follow()
    // The person may come back from the terminal and have started or gone on with a chat there. With the list, the engine
    // looks again.
    addEventListener('focus', () => listChats((cards) => cards.forEach((card) => (state.cards[card.id] = card))).catch(() => {}))
  } catch (error) {
    state.broken = error.message
  }
}
import { fromEngine } from './engine-words.js'
