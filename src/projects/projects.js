// The projects as the screens use them: whose a tab is, what it is called and which colour it wears.
import { computed, nextTick } from 'vue'
import { readSettings, saveSettings, state } from '../store.js'
import { tint } from './colours.js'
import { chatsIn } from './dialogs.js'
import { folderOf, isOrdered, keyOf, looksWith, placed, projectIn, projectsOf } from './rules.js'

const looks = computed(() => state.settings.values.projects)
/** key → { key, folder, short, name, own, colour, pinned, kept, place }, see rules.js. */
export const projects = computed(() => projectsOf(state.cards, looks.value))

/** The project of a folder, or of one of its copies. */
export const projectAt = (folder) => projectIn(folderOf({ folder }, state.cards), projects.value, looks.value)

/** Whether a folder is a copy of its project. */
export const isCopy = (folder) => projectAt(folder).key !== keyOf(folder)

/** The project that a tab belongs to, or null. `at` is as in panes.js. */
export function projectOf(at) {
  const folder = folderOf(at, state.cards)
  return folder ? projectIn(folder, projects.value, looks.value) : null
}

/** What the person calls the project of a folder. */
export const nameOf = (folder) => (folder ? projectAt(folder).name : '')

/** The colours of a tab and of its page, for `style`. */
export const tintOf = (at) => tint(projectOf(at)?.colour)

/** One change after the other, because each begins with what the last one left. */
let last = Promise.resolve()
function inTurn(work) {
  const now = last.then(async () => {
    // Another window may have changed them.
    await readSettings()
    return work()
  })
  last = now.catch(() => {})
  return now
}

/** Changes some of { name, colour, icon, pinned, kept, place, start, suggest }. It gives what was there before, for an undo with `putLook`. */
export const changeLook = (folder, values) => inTurn(async () => {
  const before = looks.value?.[keyOf(folder)] ?? null
  await saveSettings({ projects: looksWith(looks.value, folder, values) })
  return before
})

/** Takes away all that `changeLook` can set, or puts back what it gave. */
export const putLook = (folder, look = null) => changeLook(folder, { name: '', colour: '', icon: '', pinned: false, kept: false, place: null, start: null, suggest: false, ...look })

/** Among the others of its new group, its place would mean nothing. Without the pin it is still in the list. */
export const pin = (folder, pinned) => changeLook(folder, { pinned, place: null, kept: true })

/** Call it before a chat goes. A project stays in the list without its last one, until the person deletes it. */
export async function keepWithout(card) {
  const { folder, kept } = projectAt(card.copy_of ?? card.folder)
  if (!kept && chatsIn(folder, state.cards).every((chat) => chat.card.id === card.id)) await changeLook(folder, { kept: true })
}

/** Puts projects in the order that `folders()` gives once it is their turn. An empty one changes nothing. */
export const arrange = (folders) => inTurn(async () => {
  // The rows on the screen follow the settings a little later.
  await nextTick()
  const all = folders()
  if (all.length) await saveSettings({ projects: placed(looks.value, all) })
})

/** Whether the person has made an order, and the way back to that by name. */
export const ordered = computed(() => isOrdered(looks.value))
export const byName = () => inTurn(() => saveSettings({ projects: placed(looks.value, []) }))
