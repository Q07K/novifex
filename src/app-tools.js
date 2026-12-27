// Tools of the model that only the app can run, such as the browser and the canvas. The engine sends them to every
// window. The window that shows the right pane answers. If no window does, one of them opens it, see `patience`.
import { ask, on } from './engine.js'
import { first, layout } from './layout/layout.js'

const kinds = []
const channel = new BroadcastChannel('novifex-tools')
/** What tells a call that the person has stopped the work, by its id. The engine says of every call when nobody waits for it any more. */
const running = new Map()
on('chat.ask_gone', ({ ask: id }) => {
  running.get(id)?.abort()
  running.delete(id)
})
/** Calls that another window has taken. */
const taken = new Set()
channel.onmessage = ({ data }) => taken.add(data)

/**
 * How long this window leaves a call to the others, in milliseconds. The one that shows the pane does not wait at all.
 * Then comes the one with the chat, because the person looks there, then the first window. That may be closed already, so
 * in the end anyone answers. Otherwise the chat would wait for ever.
 */
function patience(chat) {
  const hasChat = layout.tabs.some(({ at }) => at.pane === 'chat' && at.chat === chat)
  if (hasChat) return first ? 300 : 500
  return first ? 700 : 900 + Math.random() * 400
}

/**
 * serveTools('browser_', {
 *   here: (chat, text, tool) => true when this window shows the pane of this chat; text is the arguments as JSON,
 *   run: async (tool, args, chat, stopped) => text for the model, or { text, pictures } with the names of pictures that the
 *        engine keeps; throw an Error with words for the model if it fails.
 *        It has to open the pane itself if the pane is not there yet. `stopped` is an AbortSignal: look at it after each
 *        wait, right before something is done.
 * })
 */
export function serveTools(prefix, { here, run }) {
  kinds.push({ prefix, here, run })
}

on('chat.app_tool', async ({ ask: id, chat, tool, arguments: text }) => {
  const kind = kinds.find(({ prefix }) => tool.startsWith(prefix))
  if (!kind) return
  const stop = new AbortController()
  running.set(id, stop)
  if (!kind.here(chat, text, tool)) await new Promise((done) => setTimeout(done, patience(chat)))
  if (taken.delete(id) || stop.signal.aborted) return
  // Two windows may show the same, so that both come here at once. Only one of them gets the lock.
  await navigator.locks.request(`novifex-tool:${id}`, { ifAvailable: true }, (lock) => lock && reply(kind, { id, chat, tool, text, stopped: stop.signal }))
})

/** What the engine hears of a call that `run` does. */
export async function replyOf(run) {
  try {
    const answer = await run()
    return answer?.pictures ? { ok: true, ...answer } : { ok: true, text: String(answer), pictures: [] }
  } catch (error) {
    return { ok: false, text: error.said ?? error.message, pictures: [] }
  }
}

async function reply(kind, { id, chat, tool, text, stopped }) {
  channel.postMessage(id)
  const answer = await replyOf(() => kind.run(tool, JSON.parse(text), chat, stopped))
  // The person may have stopped the work in the meantime. Then nobody waits for the answer any more.
  await ask('chat', 'tool_done', { ask: id, ...answer }).catch(() => {})
}
