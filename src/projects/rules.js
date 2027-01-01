// Which project something belongs to, and what the project is called. A project is a folder; a copy of it (a worktree) belongs to the
// folder it was made from. Only rules, so that they can be tested without a screen.
import { keyOf as fileKey } from '../layout/same.js'

/** The last part of each folder, with the part before it if two would look the same. */
export function namesOf(folders) {
  const parts = (folder) => folder.split(/[\\/]+/).filter(Boolean)
  const last = folders.map((folder) => parts(folder).at(-1) ?? folder)
  return Object.fromEntries(folders.map((folder, n) => {
    const twin = last.some((name, other) => other !== n && name === last[n])
    return [folder, twin ? parts(folder).slice(-2).join('/') : last[n]]
  }))
}

/** The longest name a person can give. */
export const LONGEST = 60

/** One project has one key, however its folder is written. `projects` in the settings has the same ones. */
export const keyOf = (folder) => fileKey(folder, '')

/** These belong to the whole app. */
const APART = ['evaluate', 'extend', 'settings']

/** The folder of the project that a tab belongs to, or ''. `at` is as in panes.js. */
export function folderOf(at, cards) {
  if (APART.includes(at.pane)) return ''
  const card = cards[at.chat]
  if (card) return card.kind === 'test' ? '' : (card.copy_of ?? card.folder ?? '')
  if (!at.folder) return ''
  const key = keyOf(at.folder)
  return Object.values(cards).find(({ copy_of, folder }) => copy_of && folder && keyOf(folder) === key)?.copy_of ?? at.folder
}

const last = (folder) => folder.split(/[\\/]+/).filter(Boolean).at(-1) ?? folder

/** Without any look. `short` is the name of the folder, and `name` that which the person sees. */
const plain = (folder, short = last(folder)) => ({ key: keyOf(folder), folder, short, name: short, own: '', colour: '', icon: '', pinned: false, kept: false, place: null, start: {}, suggest: false })

/**
 * Every project by its key: those with a chat, newest first, and those that are pinned or kept. `looks` is `projects` of the settings:
 * key → { folder, name, colour, icon, pinned, kept, place, start, suggest }. A project that is `kept` needs no chat to be in the list, and `place` is its
 * number in the order that the person made.
 */
export function projectsOf(cards, looks = {}) {
  const all = new Map()
  const add = (folder) => all.has(keyOf(folder)) || all.set(keyOf(folder), folder)
  Object.values(cards).filter(({ kind }) => kind !== 'test').sort((a, b) => b.changed - a.changed).forEach((card) => add(card.copy_of ?? card.folder))
  for (const { folder, pinned, kept } of Object.values(looks ?? {})) if ((pinned === true || kept === true) && typeof folder === 'string') add(folder)
  const names = namesOf([...all.values()])
  return new Map([...all].map(([key, folder]) => [key, withLook(plain(folder, names[folder]), looks?.[key])]))
}

/** A project as it is in `projectsOf`, also for a folder in which nobody has worked yet. */
export const projectIn = (folder, all, looks) => all.get(keyOf(folder)) ?? withLook(plain(folder), looks?.[keyOf(folder)])

function withLook(project, look) {
  if (!look) return project
  const own = String(look.name ?? '').trim()
  return { ...project, own, name: own || project.short, colour: String(look.colour ?? ''), icon: String(look.icon ?? ''), pinned: look.pinned === true, kept: look.kept === true, place: Number.isInteger(look.place) ? look.place : null, start: look.start ?? {}, suggest: look.suggest === true }
}

/** As the list shows them: the pinned ones first. In both groups, those without a place come first, by name, and then the others in their order. */
export const inOrder = (projects) => projects.sort((a, b) => b.pinned - a.pinned || (a.place ?? -1) - (b.place ?? -1) || a.name.localeCompare(b.name))

/** Whether the person has made an order. */
export const isOrdered = (looks) => Object.values(looks ?? {}).some(({ place }) => Number.isInteger(place))

/** `projects` of the settings with these folders in this order, or, without any, with all of them by name again. */
export function placed(looks, folders) {
  const all = folders.length ? folders.map((folder, place) => [folder, { place }]) : Object.values(looks ?? {}).filter(({ place }) => place !== undefined).map(({ folder }) => [folder, { place: null }])
  return all.reduce((before, [folder, values]) => looksWith(before, folder, values), looks)
}

/** `projects` of the settings after a change of { name, colour, icon, pinned, kept, place, start, suggest }, or null if nothing is left in it. The engine reads `suggest`. */
export function looksWith(looks, folder, values) {
  const key = keyOf(folder)
  const { name = '', colour = '', icon = '', pinned = false, kept, place, start, suggest } = { ...looks?.[key], ...values }
  const own = Object.keys(start?.extras ?? {}).length
  const begins = { ...(start?.worktree && { worktree: true }), ...(own && { extras: start.extras }) }
  const look = { folder, name: name.trim().slice(0, LONGEST), colour, icon, pinned, ...(kept && { kept }), ...(Number.isInteger(place) && { place }), ...(Object.keys(begins).length && { start: begins }), ...(suggest && { suggest: true }) }
  const rest = { ...looks }
  delete rest[key]
  if (look.name || look.colour || look.icon || look.pinned || look.kept || 'place' in look || look.start || look.suggest) rest[key] = look
  return Object.keys(rest).length ? rest : null
}

/**
 * The tools a new chat adds beyond the ones it always has. Null is left to the size of the model, and true or false is the same
 * for every model. A project keeps only what the person turned the other way, as `start`: { worktree, extras }.
 */
export const EXTRAS = { helper: false, browser: null, panes: null, canvas: null, design: false }

/** What the form of a project shows as on. */
export const shownExtras = (start, usual = EXTRAS) => Object.fromEntries(Object.entries(usual).map(([name, on]) => [name, start?.extras?.[name] ?? on ?? true]))

/** `start` of a project from what its form shows. */
export const startFrom = (worktree, shown, usual = EXTRAS) => ({ worktree, extras: Object.fromEntries(Object.entries(shown).filter(([name, on]) => on !== (usual[name] ?? true))) })
