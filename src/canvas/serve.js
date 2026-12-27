// The model's canvas tools. This small part is loaded with the app, so that a call also finds an answer while no canvas
// is open. Everything else comes when it is needed.
import { serveTools } from '../app-tools.js'
import { on } from '../engine.js'
import { beforeClose } from '../host.js'
import { open } from '../layout/layout.js'
import { keyOf, tidyPath } from '../layout/same.js'

export { keyOf, tidyPath }

/** Open design files of this window by `keyOf`. session.js fills it. */
export const sessions = new Map()

/** The design a call means: the one it names, or the one in a tab that was used last in its folder. */
export function meant({ folder, path }) {
  if (path) return sessions.get(keyOf(folder, path))
  const inside = [...sessions.values()].filter((one) => one.panes && one.key.startsWith(keyOf(folder, '')))
  return inside.sort((a, b) => b.used - a.used)[0]
}

/** Goes up when a chat has finished its work, so that the next order of the person is a new step for undo. */
const orders = {}
export const orderOf = (chat) => `${chat}:${orders[chat] ?? 0}`

on('chat.card', (card) => {
  if (!['idle', 'stopped', 'failed'].includes(card.state)) return
  orders[card.id] = (orders[card.id] ?? 0) + 1
  // The model may have changed the file with other tools.
  for (const session of sessions.values()) session.compare()
})
// Files went back, together with the chat or alone.
for (const event of ['chat.view', 'changed']) on(event, () => sessions.forEach((session) => session.compare()))

beforeClose.add(async () => {
  await Promise.all([...sessions.values()].map((session) => session.finish()))
  const lost = [...sessions.values()].filter((session) => session.dirty)
  // Its pane says why and what the person can do.
  for (const { folder, path } of lost) open({ pane: 'canvas', folder, path })
  return lost.map(({ path }) => path)
})

serveTools('canvas_', {
  here: (chat, text) => {
    const session = meant(JSON.parse(text))
    // A design that was closed here may open next to the chat in another window, but not while the model still works on it.
    return Boolean(session) && (session.panes > 0 || session.order === orderOf(chat))
  },
  run: async (tool, args, chat) => (await import('./tools.js')).run(tool, args, chat),
})
