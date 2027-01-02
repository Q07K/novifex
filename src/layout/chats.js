// The rows of the list of chats. Only rules, so that they can be tested without a screen.
import { inOrder, keyOf, projectsOf } from '../projects/rules.js'

const WORKING = ['in_line', 'reading', 'retrying', 'writing', 'running', 'asking']
export const works = (card) => WORKING.includes(card.state)

/** Newest first. Chats at work change all the time, so they stay on top in a fixed order instead of changing places. */
function byAge(a, b) {
  const [first, second] = [works(a), works(b)]
  if (first !== second) return first ? -1 : 1
  return (first ? 0 : b.changed - a.changed) || (a.id < b.id ? 1 : -1)
}

/** The ways to sort chats, from the newest or the end of the alphabet on. The id of a chat begins with the time when it was made. */
const WAYS = new Map([
  ['changed', byAge],
  ['created', (a, b) => (a.id < b.id ? 1 : -1)],
  ['name', (a, b) => b.title.localeCompare(a.title) || (a.id < b.id ? 1 : -1)],
])
export const sorts = [...WAYS.keys()]

/** Helpers and side chats belong to the chat they came from. Without it, they stand for themselves. */
export function topOf(card, cards) {
  while ((card.kind === 'side' || card.kind === 'agent') && cards[card.parent]) card = cards[card.parent]
  return card
}

/** The chat that something new belongs to: that of its pane, or of those `beside` it the one used last. `recent` ends with the newest. */
export const chatFor = (own, beside, recent) => own ?? recent.findLast((chat) => beside.includes(chat)) ?? beside.find(Boolean)

const plain = (text) => text.normalize('NFC').toLowerCase()
/** Whether every word of the search is in the text. */
export const holds = (text, search) => plain(search).split(/\s+/).every((word) => plain(text).includes(word))

/**
 * { kind: 'folder', id, folder, name, colour, icon, pinned, count, folded } and { kind: 'chat', id, card, level } in the order of the screen.
 * open: ids of the chats whose helpers and side chats are shown. folded: folders whose chats are hidden. looks: `projects` of the
 * settings. Pinned projects come first, and each group is by name or in the order of the person, so that they stay in their place. Those that are
 * pinned or kept are there without a chat, too. The chats of each are sorted by one of `sorts`, and `rising` turns that around.
 */
export function rowsOf(cards, { open = new Set(), folded = [], search = '', looks = {}, sort = 'changed', rising = false } = {}) {
  const way = WAYS.get(sort) ?? byAge
  // Chats of a model test belong to its results.
  const all = Object.values(cards).filter(({ kind }) => kind !== 'test').sort(rising ? (a, b) => way(b, a) : way)
  const [tops, under] = [new Map(), new Map()]
  const add = (map, key, card) => (map.has(key) ? map.get(key).push(card) : map.set(key, [card]))
  for (const card of all) {
    const top = topOf(card, cards)
    if (search && !holds(card.title, search)) continue
    if (top !== card && !search) {
      if (open.has(card.id)) open = new Set([...open, top.id])
      add(under, top.id, card)
    } else add(tops, keyOf(card.copy_of ?? card.folder), card)
  }
  const projects = projectsOf(cards, looks)
  const hidden = new Set(folded.map(keyOf))
  const shown = [...projects.values()].filter(({ key, pinned, kept }) => tops.has(key) || (!search && (pinned || kept)))
  return inOrder(shown).flatMap(({ key, folder, name, colour, icon, pinned }) => {
    const chats = tops.get(key) ?? []
    const shut = !search && hidden.has(key)
    const head = { kind: 'folder', id: `folder:${folder}`, folder, name, colour, icon, pinned, count: chats.length, folded: shut }
    const row = (card, level) => ({ kind: 'chat', id: card.id, card, level })
    return [head, ...(shut ? [] : chats.flatMap((card) => [row(card, 2), ...(open.has(card.id) ? (under.get(card.id) ?? []).map((c) => row(c, 3)) : [])]))]
  })
}
