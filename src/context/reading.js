// What the engine knows about the context of a chat, read again whenever the chat grows.
import { onBeforeUnmount, ref, watch } from 'vue'
import { ask } from '../engine.js'
import { state } from '../store.js'

/** Results can come many times a second. */
const PAUSE = 250

/**
 * `chat` gives the id, and `wanted` says whether somebody looks. The last good answer stays while a new one is read, and
 * also if that fails.
 */
export function useContext(chat, wanted = () => true) {
  const context = ref(null)
  const problem = ref('')
  let timer
  let turn = 0

  async function read() {
    clearTimeout(timer)
    timer = undefined
    const mine = ++turn
    try {
      const found = await ask('chat', 'context', { chat: chat() })
      if (mine === turn) [context.value, problem.value] = [found, '']
    } catch (error) {
      if (mine === turn) problem.value = error.message
    }
  }
  const soon = () => (timer ??= setTimeout(read, PAUSE))

  watch(() => wanted() && chat(), (id, old) => {
    if (!id) return
    if (old && old !== id) context.value = null
    read()
  }, { immediate: true })
  watch(() => state.chats[chat()]?.items.length, () => wanted() && soon())
  // The ring has a new number, and no other number may stand beside it for long.
  watch(() => state.chats[chat()]?.meter, () => wanted() && read())
  onBeforeUnmount(() => {
    clearTimeout(timer)
    turn++
  })
  return { context, problem, read }
}
