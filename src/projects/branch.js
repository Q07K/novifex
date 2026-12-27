// The branch that a folder is on. Branches also change outside of the app, and nobody tells it. So it is asked again when the person
// comes back to the window or the tab, and when a chat in the folder has done something.
import { inject, onScopeDispose, reactive, watch } from 'vue'
import { ask, on } from '../engine.js'
import { works } from '../layout/chats.js'
import { oneByOne } from '../one-by-one.js'
import { whenBack } from '../review/again.js'
import { keyOf } from './rules.js'

/** key of a folder → the name of its branch, or '' */
const branches = reactive({})
const readers = new Map()

/**
 * Asks for the branch once more, and every page that shows it follows. For whoever knows that it may be another one now, for example
 * after a command in a terminal. Several pages may show the same folder, but it is asked only once at a time.
 */
export function readBranch(folder) {
  const key = keyOf(folder)
  const read = () => ask('work', 'branch', { folder }).then((name) => (branches[key] = name ?? ''), () => (branches[key] ??= ''))
  if (!readers.has(key)) readers.set(key, oneByOne(read))
  return readers.get(key)()
}

/** For a page in a tab: const branch = useBranch(() => folder). `branch()` is undefined until it is known, and '' without one. */
export function useBranch(folder) {
  const tab = inject('tab')
  // A tab that comes back asks anyway.
  const read = () => void (tab.shown && folder() && readBranch(folder()))
  watch(folder, read, { immediate: true })
  whenBack(read)
  // While another program works on a chat, its card comes every other second.
  const off = on('chat.card', (card) => folder() && keyOf(card.folder) === keyOf(folder()) && card.state !== 'elsewhere' && !works(card) && read())
  onScopeDispose(off)
  return () => folder() && branches[keyOf(folder())]
}
