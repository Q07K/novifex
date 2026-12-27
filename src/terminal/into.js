// Brings a command from the chat into a terminal. A model wrote it, so it never runs by itself: the person presses Enter.
import { layout, show } from '../layout/layout.js'
import { brought, live } from './live.js'
import { newTerminal, terminalsIn } from './open.js'
import { isWaiting } from './output.js'

/** Whether the shell can take a command. One that nobody has seen since the app began says so itself later. */
export function isFree(one) {
  return !one || (!one.failed && one.ended === null && isWaiting(one.text(1), one.busy))
}

export function putInto(folder, text, chat) {
  const id = terminalsIn(folder).findLast(({ at }) => !brought.has(at.id) && isFree(live.get(at.id)))?.at.id ?? newTerminal({ folder, chat }, { where: 'side' }).id
  brought.set(id, text)
  show(layout.tabs.find(({ at }) => at.id === id).id)
}
