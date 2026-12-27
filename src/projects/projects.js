// The projects as the screens use them: whose a tab is, what it is called and which colour it wears.
import { computed } from 'vue'
import { readSettings, saveSettings, state } from '../store.js'
import { tint } from './colours.js'
import { folderOf, keyOf, looksWith, projectIn, projectsOf } from './rules.js'

const looks = computed(() => state.settings.values.projects)
/** key → { key, folder, short, name, own, colour, pinned }, see rules.js. */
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

/** Changes some of { name, colour, icon, pinned, start }. It gives what was there before, for an undo with `putLook`. */
export async function changeLook(folder, values) {
  // Another window may have changed them.
  await readSettings()
  const before = looks.value?.[keyOf(folder)] ?? null
  await saveSettings({ projects: looksWith(looks.value, folder, values) })
  return before
}

/** Takes away all that `changeLook` can set, or puts back what it gave. */
export const putLook = (folder, look = null) => changeLook(folder, { name: '', colour: '', icon: '', pinned: false, start: null, ...look })
