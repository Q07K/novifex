// Which chats a person should look at, and telling them when the window is not in front.
import { computed, reactive, ref, watch, watchEffect } from 'vue'
import { on } from '../engine.js'
import { callAttention } from '../host.js'
import { nameOf } from '../panes.js'
import { state } from '../store.js'
import { works } from './chats.js'
import { kept } from './kept.js'
import { first, isRead, layout, seen, tabOf } from './layout.js'
import { talkOf } from './same.js'

const front = ref(document.hasFocus())
addEventListener('focus', () => (front.value = true))
// The focus can move into a frame of the page. Then the window is still in front.
addEventListener('blur', () => setTimeout(() => (front.value = document.hasFocus())))

/** Chats that ended while nobody looked: {id: true}. */
export const ended = reactive({})
/** Those that ended while the window was not in front. The title counts them until the person comes back. */
const away = reactive(new Set())
/** When a failed chat was last looked at, by id. All windows of the app share it. */
const known = kept('novifex-failed', { chats: {} })
addEventListener('storage', ({ key, newValue }) => {
  if (key === 'novifex-failed' && newValue) known.chats = JSON.parse(newValue).chats
})

/** Chats that cannot go on without the person, newest first: with a question, or failed and not looked at yet. */
export const waiting = computed(() => {
  const asks = new Set(Object.values(state.asks).map((ask) => ask.chat))
  const waits = (card) => card.state === 'asking' || asks.has(card.id) || (card.state === 'failed' && card.kind !== 'agent' && !(known.chats[card.id] >= card.changed))
  return Object.values(state.cards).filter(waits).sort((a, b) => b.changed - a.changed)
})

/** The person has just seen this chat in another window, so this one has nothing to say about it. */
const others = new BroadcastChannel('novifex-seen')
const elsewhere = new Map()
others.onmessage = ({ data: chat }) => {
  delete ended[chat]
  away.delete(chat)
  elsewhere.set(chat, Date.now())
}

watchEffect(() => {
  if (!front.value) return
  for (const id of seen.value.keys()) {
    const at = tabOf(id)?.at
    const card = at && state.cards[talkOf(at)]
    if (!card) continue
    delete ended[card.id]
    others.postMessage(card.id)
    // Only failed chats are of interest, so the list stays short.
    if (card.state === 'failed' && !(known.chats[card.id] >= card.changed)) {
      const old = Object.entries(known.chats).filter(([id]) => state.cards[id]?.state === 'failed')
      known.chats = { ...Object.fromEntries(old), [card.id]: card.changed }
    }
  }
})

/** The first window speaks for every chat, the others for those they show. */
const ours = (chat) => first || layout.tabs.some(({ at }) => at.chat === chat || talkOf(at) === chat)

let called = false
watch(front, () => {
  called = false
  away.clear()
})

const before = new Map()
watch(() => state.ready, () => Object.values(state.cards).forEach((card) => before.set(card.id, card)))
on('chat.card', (card) => {
  const old = before.get(card.id)
  before.set(card.id, card)
  if (works(card)) {
    delete ended[card.id]
    away.delete(card.id)
  }
  // A helper reports to its chat, not to the person. Whoever stops a chat knows that it ended.
  const finished = old && works(old) && ['idle', 'failed'].includes(card.state) && card.kind !== 'agent'
  const asks = card.state === 'asking' && old?.state !== 'asking'
  if (!finished && !asks) return
  if (finished && card.state === 'idle' && !(front.value && isRead(card.id))) ended[card.id] = true
  if (finished && !front.value) away.add(card.id)
  // A window in front needs a moment to say that it shows this chat.
  setTimeout(() => {
    if (front.value || called || !ours(card.id) || Date.now() - elsewhere.get(card.id) < 1000) return
    called = true
    callAttention()
  }, 300)
})
on('chat.removed', ({ chat }) => {
  delete ended[chat]
  away.delete(chat)
  before.delete(chat)
})

/** Nobody else may write the title. On the start page it is exactly "Novifex": that tells the smoke test that the page loaded. */
watchEffect(() => {
  const count = [...new Set([...waiting.value.map(({ id }) => id), ...away])].filter(ours).length
  const at = tabOf(layout.active)?.at
  const name = [at && nameOf(at).full, 'Novifex'].filter(Boolean).join(' - ')
  document.title = count ? `(${count}) ${name}` : name
})
