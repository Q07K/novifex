// Comments on elements of a page, in the browser and in the preview of results. They live as long as the window: the page is
// not ours, so there is no file for them, and what counts is in the chat.
import { reactive } from 'vue'
import { answered, numbered, reworded, unanswered } from './rules.js'
import { collect, progressOf, serveComments, withdraw } from './sent.js'

const boards = new Map()

/**
 * The comments of one page. A thread is {id, n, name, picked, at, entries}, with the elements as the page told them and the
 * place of its pin in the last one. `note` is what is written for elements that have no comment
 * yet, and `told` what happened last.
 */
export function boardOf(key) {
  if (!boards.has(key)) boards.set(key, reactive({ key, count: 0, threads: [], note: '', answers: {}, told: '' }))
  return boards.get(key)
}
/** Forgets the pages whose key begins like this. */
export const dropBoards = (start) => [...boards.keys()].filter((key) => key.startsWith(start)).forEach((key) => boards.delete(key))

const entry = (text) => ({ id: crypto.randomUUID(), text })
/** Returns the new thread. */
export function add(board, { name, picked, at }, text) {
  board.threads.push({ id: crypto.randomUUID(), n: ++board.count, name, picked, at, entries: [entry(text)] })
  return board.threads.at(-1)
}
export const reply = (thread, text) => thread.entries.push(entry(text))
export function remove(board, id) {
  board.threads = board.threads.filter((thread) => thread.id !== id)
  withdraw(id)
}

/** It is neither in a message box nor sent, and has no answer. */
export const isLeft = ({ id, entries }) => !progressOf(id) && unanswered(entries).length > 0

/** Puts a comment into a message box. `make(picked, note)` gives the piece for elements, and `to` is {chat, folder}. */
export function give(board, thread, make, to) {
  // Its entries can change before this is needed, with words from the message box.
  const noteOf = (last) => unanswered(thread.entries, last).map(({ text }) => text).join('\n')
  // The person may write about "1" and "2" in the same message.
  const piece = (last) => numbered(make(thread.picked, noteOf(last)), thread.n)
  return collect([{ id: thread.id, last: thread.entries.at(-1).id, piece }], { home: 'page', key: board.key, ...to })
}

/** For pins.js. */
export const pinsOf = (board) => board.threads.map(({ id, n, picked, at }) => {
  const { selector, tag, text, row, others } = picked.at(-1)
  return { id, label: `${n}${progressOf(id)?.state === 'works' ? '…' : ''}`, old: { selector, tag: /^<?([\w-]+)/.exec(tag)?.[1] ?? '*', text, row, others }, at }
})

const threadOf = (key, id) => boards.get(key)?.threads.find((thread) => thread.id === id)
serveComments('page', {
  has: (key, id) => Boolean(threadOf(key, id)),
  answer(key, id, last, { model, text }) {
    const thread = threadOf(key, id)
    thread.entries = answered(thread.entries, last, { ...entry(text), agent: model })
  },
  reword(key, id, last, old, text) {
    const thread = threadOf(key, id)
    const now = reworded(thread.entries, last, old, text)
    thread.entries = now.entries
    return now.last
  },
})
