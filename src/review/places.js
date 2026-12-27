// Where the person was in the changes of each chat, for coming back to its tab.
import { reactive } from 'vue'
import { on } from '../engine.js'

/** By chat: { path, scroll, writing: { path: comment }, check }, with the check of CheckBar.vue. */
export const places = reactive({})

export function placeOf(chat) {
  places[chat] ??= { path: '', scroll: 0, writing: {}, check: {} }
  return places[chat]
}

/** Chats whose files are being put back, by chat: { done, of }. */
export const returning = reactive({})
on('putting_back', ({ chat, done, of }) => {
  if (done < of) returning[chat] = { done, of }
  else delete returning[chat]
})
on('engine', () => Object.keys(returning).forEach((chat) => delete returning[chat]))

// A check goes on while no pane shows it.
on('checking', ({ chat, text }) => {
  const check = places[chat]?.check
  if (check?.since) check.output = (check.output + text).slice(-20_000)
})
