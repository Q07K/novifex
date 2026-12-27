// The terminals of this window for the model, see use.js and engine/src/tools/panes.rs.
import { serveTools } from '../app-tools.js'
import { isBeside, isIn, isSeen, layout, showFor } from '../layout/layout.js'
import { state } from '../store.js'
import { live } from './live.js'
import { words } from '../words.js'
import { terminalUse } from './use.js'

const t = words({
  en: { numbered: 'Terminal {number} {name}' },
  ko: { numbered: '터미널 {number} {name}' },
})

/** The terminals beside a chat, and those in its folder. */
export function terminalsOf(chat, folder = state.cards[chat]?.folder) {
  return layout.tabs.filter(({ at }) => at.pane === 'terminal' && (isIn(folder, at.folder) || isBeside(at, chat))).map(({ at }) => {
    const one = live.get(at.id)
    const number = one?.number ?? 0
    return { id: at.id, number, folder: at.folder, shell: at.shell, seen: isSeen(at), live: one, title: t('numbered', { number, name: one?.name ?? '' }).trim() }
  })
}

const atOf = (id) => layout.tabs.find(({ at }) => at.pane === 'terminal' && at.id === id)?.at
/** It comes to the front beside the chat, and the keyboard stays where it is. */
export const bringUp = (id, chat) => Boolean(atOf(id)) && showFor(chat, atOf(id))
function begin({ folder, shell, chat }) {
  const at = { pane: 'terminal', id: crypto.randomUUID(), folder, shell, chat }
  showFor(chat, at)
  return at.id
}

const use = terminalUse({ list: terminalsOf, open: begin, show: bringUp })
export const isModels = (chat, one) => use.isOwn(chat, one)
export const forget = (id) => use.forget(id)

/** The engine has one of two shells and tells their names to the model. */
const shellOf = (name) => (name.startsWith('bash') ? 'bash' : 'powershell')

serveTools('terminal_', {
  here(chat, text, tool) {
    const { terminal } = JSON.parse(text)
    const all = terminalsOf(chat).filter(({ number }) => number)
    if (terminal != null) return all.some(({ number }) => number === terminal)
    // The model knows of the terminals in the window with its chat. Another window can have some of the same folder.
    if (all.some((one) => use.isOwn(chat, one))) return true
    return layout.tabs.some(({ at }) => at.pane === 'chat' && at.chat === chat) && (tool === 'terminal_run' || all.length > 0)
  },
  run(tool, values, chat, stopped) {
    if (tool === 'terminal_where') return use.where(chat, values)
    if (tool === 'terminal_look') return use.look(chat, values)
    if (tool === 'terminal_type') return use.type(chat, values)
    return use.run(chat, { ...values, shell: shellOf(values.shell) }, stopped)
  },
})
