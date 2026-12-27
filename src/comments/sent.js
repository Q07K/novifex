// Comments on their way to a chat, and the answers on their way back. A comment first goes into the message box of its
// chat, next to all else that is there, so that one message can take many along. The comments themselves are kept
// elsewhere: those on layers in the file of the design, those on elements in board.js. Each of these places is a `home`.
import { reactive, shallowReactive, watch } from 'vue'
import { isWorking } from '../chat/status.js'
import { ask, on } from '../engine.js'
import { chatIn, isSeen, open } from '../layout/layout.js'
import { draftOf, drafts, toText } from '../pieces.js'
import { state } from '../store.js'
import { answerTo, placeOf } from './rules.js'
import { t } from './words.js'

/**
 * Comments that a chat has got and not answered yet, by their id: {home, key, chat, message, last}, with the last entry
 * that was sent, and the home and the key of the place where the comment is.
 */
const sent = reactive({})
/** All windows know them, because a design may move to another one before the answer comes. */
const windows = new BroadcastChannel('novifex-comments')
windows.onmessage = ({ data: { id, one, words } }) => {
  if (words) heard(words)
  else if (!id) for (const [id, one] of Object.entries(sent)) windows.postMessage({ id, one: JSON.parse(JSON.stringify(one)) })
  else if (one) sent[id] = one
  else delete sent[id]
}
windows.postMessage({})
function keep(id, one) {
  sent[id] = one
  windows.postMessage({ id, one })
}
function drop(id) {
  delete sent[id]
  windows.postMessage({ id })
}

const homes = {}
/**
 * `home` is {has(key, id), answer(key, id, last, {model, text}), reword(key, id, last, old, text)}: whether a comment is open
 * in this window, what gives it the answer to all up to its entry `last`, and what changes the words of all that is in the
 * message box, up to that entry. This one returns the id of the last entry, which can be another one then.
 */
export const serveComments = (name, home) => (homes[name] = home)

/** Our own engine works on it, and it is a chat of the person. */
export const isTheirs = (card) => Boolean(card) && !card.gone && ['main', 'fork'].includes(card.kind)
/** The chat that a comment goes to: its own one, or one in view that works in the same folder. `fits` says which can do it. */
export const chatFor = (own, folder, fits = isTheirs) => (fits(state.cards[own]) ? own : chatIn(folder, fits))

// In the message box. The piece of a comment has {id, home, key, last, note} as its `comment`.
// A chat that was deleted leaves its box behind.
const boxOf = (id) => Object.keys(drafts).find((box) => (box === 'new' || state.cards[box]) && drafts[box].pieces.some(({ comment }) => comment?.id === id))
/** Takes a comment out of the message boxes, for example because it is settled. */
export function withdraw(id, except) {
  for (const [box, draft] of Object.entries(drafts))
    if (box !== except && draft.pieces.some(({ comment }) => comment?.id === id)) draft.pieces = draft.pieces.filter(({ comment }) => comment?.id !== id)
}
/** How much there is in the message box of a chat, or of a new one, beside this comment. */
export const waitingIn = (chat, id) => (drafts[chat || 'new']?.pieces ?? []).filter(({ comment }) => !id || comment?.id !== id).length
/** The person can change the words of a comment in the message box, too. Returns the id of its last entry. */
const reword = ({ note, comment: { id, home, key, last, note: old } }) => (note !== old && homes[home]?.has(key, id) ? homes[home].reword(key, id, last, old, note) : last)
/** They were changed and sent in another window than that of the comment. */
function heard(words) {
  const { id, home, key } = words.comment
  if (sent[id] && homes[home]?.has(key, id)) keep(id, { ...sent[id], last: reword(words) })
}

/**
 * Puts these comments into the message box of the chat: each is {id, last, piece}, with the id of its last entry and a
 * function that makes what the chat gets of it, without what it has got up to an entry. Without a chat, it is that of a new one.
 */
export async function collect(comments, { home, key, chat, folder }) {
  // What the same chat has got already is not said twice.
  const again = comments.some(({ id }) => chat && sent[id]?.chat === chat)
  const view = again && (await viewOf(chat))
  const box = chat || 'new'
  for (const { id, last, piece } of comments) {
    const old = draftOf(box).pieces.find(({ comment }) => comment?.id === id)
    if (old) reword(old)
    // Without the words that the person has emptied in the row.
    const from = old?.comment.note.trim() && !old.note.trim() ? old.comment.last : old?.comment.from
    const item = piece(from ?? (view && sent[id]?.chat === chat && has(view, sent[id].message) ? sent[id].last : ''))
    const now = { ...item, comment: { id, home, key, last, note: item.note, ...(from && { from }) } }
    withdraw(id, box)
    // The old one stays as it is, because a message with it may be on its way right now.
    if (old) draftOf(box).pieces = draftOf(box).pieces.map((one) => (one === old ? { ...now, id: old.id } : one))
    else draftOf(box).pieces.push(now)
  }
  if (!chat) openNew(folder)
}

/** The message boxes that are open in this window: what sends them, by the id of their chat or "new". */
const boxes = shallowReactive({})
/** Returns what ends it. */
export function serveBox(chat, send) {
  boxes[chat] = send
  return () => boxes[chat] === send && delete boxes[chat]
}
const opened = (chat) => new Promise((done) => {
  const end = () => (stop(), clearTimeout(timer), done())
  const timer = setTimeout(end, 5000)
  const stop = watch(() => boxes[chat], (send) => send && setTimeout(end))
})
/**
 * Sends the message box of a chat with all that is in it, as its own button does. What is wrong with it is told there, so it
 * comes into view then. Returns what to tell the person, or '' if it is not on its way. A new chat only starts if they can
 * see its folder, and what it may ask them.
 */
export async function sendBox(chat, folder) {
  if (chat && !boxes[chat]) {
    open({ pane: 'chat', chat }, { where: 'side' })
    await opened(chat)
  }
  if (!chat && !(boxes.new && isSeen({ pane: 'new' }))) return openNew(folder)
  await boxes[chat || 'new']?.()
  if (waitingIn(chat)) {
    if (chat) open({ pane: 'chat', chat }, { where: 'side' })
    return ''
  }
  return chat ? t('sentTo', { chat: state.cards[chat].title }) : t('begun')
}
function openNew(folder) {
  open({ pane: 'new', ...(folder && { folder }) }, { where: 'side' })
  return ''
}

/** What this window has sent, by its text, for messages that the person takes back. */
const told = new Map()
/** The pieces of a message as they are now. While it is on its way, the person can go on writing in the box. */
export const copyOf = (pieces) => pieces.map((item) => ({ ...item }))
/** A message with these pieces, as `copyOf` gave them, has gone to a chat. From now on, their comments wait for its answer. */
export function went(chat, pieces) {
  for (const item of pieces.filter(({ comment }) => comment)) {
    const comment = { ...item.comment, last: reword(item), note: item.note }
    const { id, home, key, last } = comment
    const message = toText({ pieces: [item], text: '' })
    told.set(message, comment)
    keep(id, { home, key, chat, last, message })
    if (item.note !== item.comment.note) windows.postMessage({ words: { note: item.note, comment: { ...item.comment } } })
    // A reply that came into the box meanwhile goes without what the chat knows by now.
    for (const { pieces } of Object.values(drafts))
      for (const one of pieces) if (one.comment?.id === id && one.note.startsWith(`${item.note}\n`)) one.note = one.comment.note = one.note.slice(item.note.length + 1)
  }
}
/** Puts the pieces of a message that was taken back into the box of its chat. Those of comments belong to them again. */
export function backIn(chat, pieces) {
  for (const item of pieces) {
    const comment = told.get(toText({ pieces: [item], text: '' }))
    const later = comment && drafts[boxOf(comment.id)]?.pieces.find((one) => one.comment?.id === comment.id)
    if (later) {
      // It can have these words already, if the comment has gone to another chat since then.
      if (`${later.note}\n`.startsWith(`${item.note}\n`)) continue
      later.comment.note = `${item.note}\n${later.comment.note}`
      later.note = `${item.note}\n${later.note}`
    } else draftOf(chat).pieces.push({ ...item, ...(comment && { comment }), id: crypto.randomUUID() })
  }
}

/** Where a comment is: {chat, state}, with the state "drafted", "asks", "works", "halted" or "sent", or null. */
export function progressOf(id) {
  const box = boxOf(id)
  if (box) return { chat: state.cards[box] ? box : '', state: 'drafted' }
  const { chat } = sent[id] ?? {}
  const card = state.cards[chat]
  if (!card) return null
  if (card.state === 'asking') return { chat, state: 'asks' }
  if (isWorking(card)) return { chat, state: 'works' }
  return { chat, state: ['stopped', 'failed'].includes(card.state) ? 'halted' : 'sent' }
}

/** The chat as it is now, or null if it cannot be read. */
const viewOf = (chat) => ask('chat', 'open', { chat }).catch(() => null)
const has = (view, message) => placeOf(view.items, message) >= 0 || view.queue.some(({ text }) => text.includes(message))

/** Who has answered. Of another program, nobody knows the model. */
const nameOf = ({ model, guest }) => model || { claude: 'Claude Code', codex: 'Codex' }[guest] || guest || t('agent')

/** Puts the answers of a chat that has finished to the comments that are open in this window. */
async function gather(chat) {
  const isHere = ([id, one]) => one.chat === chat && homes[one.home]?.has(one.key, id)
  const waiting = Object.entries(sent).filter(isHere)
  const view = waiting.length && (await viewOf(chat))
  if (!view || isWorking(view.card)) return
  for (const [id, one] of waiting) {
    // Meanwhile the person may have sent another one.
    if (sent[id]?.message !== one.message) continue
    // They have taken the message back, or the chat went back to before it.
    if (!has(view, one.message)) drop(id)
    if (!sent[id] || view.card.state !== 'idle' || placeOf(view.items, one.message) < 0 || !isHere([id, one])) continue
    const text = answerTo(view.items, one.message)
    drop(id)
    // Without an answer, it was stopped, and the person went on with something else. The comment can be sent again.
    if (text) homes[one.home].answer(one.key, id, one.last, { model: nameOf(view.card), text })
  }
}
/** For comments that were not open when their answers came. */
export const catchUp = (key) => new Set(Object.values(sent).filter((one) => one.key === key).map(({ chat }) => chat)).forEach(gather)

on('chat.card', (card) => isWorking(card) || gather(card.id))
// A message can also be taken back while the chat rests.
on('chat.view', ({ card }) => gather(card.id))
on('chat.queue', ({ chat }) => isWorking(state.cards[chat]) || gather(chat))
on('chat.removed', ({ chat }) => {
  for (const id of Object.keys(sent)) if (sent[id].chat === chat) delete sent[id]
})
