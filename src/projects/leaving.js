// The tabs of a project that is deleted. They can stand in several windows, and each window knows only its own. So the one with the
// question asks the others what they have, tells them to close it, and tells them again when the person wants it back.
import { closeTogether, fine, layout } from '../layout/layout.js'
import { state } from '../store.js'
import { tabsIn } from './dialogs.js'

const windows = new BroadcastChannel('novifex-projects')

/** The tabs of this window. One that is of no use without its chat closes when the chat goes. */
const tabsOf = (folder) => tabsIn(folder, layout.tabs, state.cards, ({ pane }) => !fine({ pane }))

/** How many tabs of this window would go and stay, and in how many something is lost, as `tabsIn` says it. */
export function countHere(folder) {
  const { going, staying, losing } = tabsOf(folder)
  return { going: going.length, staying: staying.length, losing: losing.length }
}

/** Calls `hear(counts)` for each other window. Returns a function that ends this. */
export function countThere(folder, hear) {
  const key = crypto.randomUUID()
  asked.set(key, hear)
  windows.postMessage({ count: folder, key })
  return () => asked.delete(key)
}
const asked = new Map()

/** Closes them in this window and returns the way back. A tab that stays open forgets its chat when that goes. */
function closeHere(folder) {
  const { going, staying } = tabsOf(folder)
  const linked = staying.map((tab) => [tab, tab.at.chat])
  const openAgain = going.length ? closeTogether(going.map(({ id }) => id)) : () => {}
  return () => {
    for (const [{ at }, chat] of linked) if (state.cards[chat]) at.chat ??= chat
    openAgain()
  }
}

/** Closes them in every window. Call it before the chats go, or their tabs would go with them and nobody would know the places. */
export function closeEverywhere(folder) {
  const key = crypto.randomUUID()
  const openHere = closeHere(folder)
  windows.postMessage({ close: folder, key })
  /** `chats` are those that came back. Another window may hear of them later than this one. */
  return (chats = []) => {
    openHere()
    windows.postMessage({ open: chats, key })
  }
}

/** The ways back of this window for what others have closed here. */
const ways = new Map()
/** So long another window waits for the chats, in milliseconds. One of them may not have come back. */
const WAIT = 3000

async function openLater(key, chats) {
  const end = performance.now() + WAIT
  while (!chats.every((id) => state.cards[id]) && performance.now() < end) await new Promise((done) => setTimeout(done, 50))
  ways.get(key)?.()
  // Without chats, something could not be deleted. The person can still take back the rest.
  if (chats.length) ways.delete(key)
}

windows.onmessage = ({ data: { key, count, counts, close, open } }) => {
  if (count) windows.postMessage({ key, counts: countHere(count) })
  else if (counts) asked.get(key)?.(counts)
  else if (close) ways.set(key, closeHere(close))
  else if (open) openLater(key, open)
}
