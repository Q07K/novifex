// The keys of the window. Every pane may use a key itself: it calls `preventDefault`, and then nothing happens here.
import { enter } from './keyboard.js'
import { chatNear, closeAll, layout, listOpen, moveTab, open, openAside, reopen, shown, splitWith, step, stepTo, tabOf, used } from './layout.js'
import { toggleTerminal } from '../terminal/open.js'
import { state } from '../store.js'

const dialog = (name) => () => (layout.dialog = { name })

/** Goes round through the list of chats and all panes. */
function nextPane(by) {
  const list = document.getElementById('chats')
  const stops = [...(list ? ['list'] : []), ...shown.value.leaves.map(({ leaf }) => leaf.id)]
  const now = list?.closest('nav').contains(document.activeElement) ? 'list' : used().id
  const goal = stops.at((stops.indexOf(now) + by) % stops.length)
  if (goal === 'list') return list.focus()
  layout.focus = goal
  enter(layout.active)
}

/** Questions beside the chat in use. In a tab with questions, that is the chat they are about. */
function ask() {
  const chat = chatNear(used())
  if (state.cards[chat] && state.cards[chat].kind !== 'side') openAside({ chat })
}

/** Names are the keys of the texts in Keys.vue. Several keys that belong together share one line there. */
export const keys = [
  { name: 'new', keys: ['Ctrl+N'], run: () => open({ pane: 'new' }) },
  { name: 'switch', keys: ['Ctrl+K'], run: dialog('switch') },
  { name: 'side', keys: ['Ctrl+B'], run: () => (listOpen.value = !listOpen.value) },
  { name: 'aside', keys: ['Ctrl+;'], run: ask },
  { name: 'terminal', keys: ['Ctrl+`'], run: toggleTerminal },
  { name: 'close', keys: ['Ctrl+W'], run: () => closeAll(layout.active) },
  { name: 'reopen', keys: ['Ctrl+Shift+T'], run: reopen },
  { name: 'next', keys: ['Ctrl+Tab'], run: () => step(1) },
  { name: 'previous', keys: ['Ctrl+Shift+Tab'], run: () => step(-1) },
  { name: 'number', keys: ['Ctrl+1', 'Ctrl+9'], many: true, run: stepTo },
  { name: 'pane', keys: ['F6'], run: () => nextPane(1) },
  { name: 'paneBack', keys: ['Shift+F6'], run: () => nextPane(-1) },
  { name: 'right', keys: ['Ctrl+\\'], run: () => splitWith(layout.active, 'right') },
  { name: 'down', keys: ['Ctrl+Shift+\\'], run: () => splitWith(layout.active, 'bottom') },
  { name: 'move', keys: ['Ctrl+Shift+PageUp'], run: () => moveTab(-1) },
  { name: 'moveBack', keys: ['Ctrl+Shift+PageDown'], run: () => moveTab(1) },
  { name: 'keys', keys: ['Ctrl+/'], run: dialog('keys') },
]

/** The keys of one of these, for a menu. */
export const keysOf = (name) => keys.find((key) => key.name === name).keys[0]

/** "Ctrl+Shift+T" for a key press. Korean letters count as the Latin ones on the same key. */
function nameOf({ key, code, ctrlKey, shiftKey }) {
  let name = key.length > 1 ? key : key.toUpperCase()
  if (!/^[\x20-\x7e]+$/.test(key) || key === 'Process') name = code.replace(/^Key|^Digit/, '')
  if (code === 'Backslash') name = '\\'
  // With the Korean keyboard these are other letters or none.
  if (name === 'Semicolon') name = ';'
  if (name === 'Backquote') name = '`'
  if (/^Digit[1-9]$/.test(code)) name = code.at(-1)
  return `${ctrlKey ? 'Ctrl+' : ''}${shiftKey ? 'Shift+' : ''}${name}`
}

/** The canvas has its own meaning for these: numbers for the zoom, and B for bold text. */
const CANVAS = ['Ctrl+B', ...Array.from({ length: 9 }, (_, n) => `Ctrl+${n + 1}`)]

addEventListener('keydown', (event) => {
  // Alt with Ctrl writes letters on some keyboards.
  if (event.defaultPrevented || event.isComposing || event.altKey || event.metaKey) return
  const name = nameOf(event)
  const number = /^Ctrl\+([1-9])$/.exec(name)?.[1]
  const key = keys.find((key) => (key.many ? number : key.keys.includes(name)))
  if (!key || document.querySelector('dialog:modal')) return
  if (CANVAS.includes(name) && tabOf(layout.active)?.at.pane === 'canvas' && document.getElementById(`view-${layout.active}`)?.contains(event.target)) return
  if (name === 'Ctrl+B' && event.target.isContentEditable) return
  event.preventDefault()
  key.run(Number(number))
})
