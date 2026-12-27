// Opens terminals from anywhere in the app. What one looks like is in Terminal.vue.
import { kept } from '../layout/kept.js'
import { chatNear, layout, open, show, tabOf, used, isIn } from '../layout/layout.js'
import { foldersIn, state } from '../store.js'

/** The shell that the person chose last, and whether a screen reader finds what a terminal shows. */
export const last = kept('novifex-terminal', { shell: '', reader: false })

/** `shell` is an id of `shells()` in host.js. Without one, it is what the person chose last. */
export function newTerminal({ folder, shell = '', chat }, how) {
  if (shell) last.shell = shell
  const at = { pane: 'terminal', id: crypto.randomUUID(), folder, shell: last.shell, chat }
  open(at, how)
  return at
}

/** The terminals of a folder in this window, the newest last. */
export const terminalsIn = (folder) => layout.tabs.filter(({ at }) => at.pane === 'terminal' && isIn(folder, at.folder))

/** Goes to the terminal of the folder in use, or opens one beside it. In a terminal, it goes back to the chat. */
export function toggleTerminal() {
  const here = tabOf(layout.active)?.at
  const chat = chatNear(used())
  if (here?.pane === 'terminal') {
    const back = layout.tabs.find(({ at }) => at.pane === 'chat' && at.chat === (here.chat ?? chat))
    return back && show(back.id)
  }
  const folder = here?.folder ?? state.cards[chat]?.folder ?? foldersIn(state.cards)[0]
  if (!folder) return
  const newest = terminalsIn(folder).at(-1)
  if (newest) return show(newest.id)
  const { id } = newTerminal({ folder, chat }, { where: 'side' })
  show(layout.tabs.find(({ at }) => at.id === id).id)
}
