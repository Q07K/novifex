// What the two dialogs of a project decide. Only rules, so that they can be tested without a screen.
import { topOf, works } from '../layout/chats.js'
import { same } from '../layout/same.js'
import { folderOf, keyOf } from './rules.js'

/** What the field with the name means for `changeLook`. Its text can be that of the list, where a folder with a twin has a longer name. */
export const nameFrom = (text, { short }) => (text.trim() === short ? '' : text.trim())

/** Two tabs for the preview: open ones of the project, the shown one first, and otherwise some that it could have. */
export function samplesOf(folder, tabs, cards, active) {
  const its = tabsIn(folder, tabs, cards).its.sort((a, b) => (b.id === active) - (a.id === active)).map(({ at }) => at)
  const all = [...its, { pane: 'new', folder }, { pane: 'files', folder }]
  return all.filter((at, n) => all.findIndex((other) => same(other, at)) === n).slice(0, 2)
}

/** The chats of a project as the list shows them: [{ card, family }]. `family` are the helpers and side chats of each. */
export function chatsIn(folder, cards) {
  const found = new Map()
  for (const card of Object.values(cards)) {
    const top = topOf(card, cards)
    if (top.kind === 'test' || keyOf(top.copy_of ?? top.folder) !== keyOf(folder)) continue
    if (!found.has(top)) found.set(top, { card: top, family: [] })
    if (card !== top) found.get(top).family.push(card)
  }
  return [...found.values()]
}

/**
 * The tabs of a project, `its`: `going` close with it, `staying` do not, because something in them would be lost. A tab that `needsChat`
 * shows nothing else, so it goes with its chat all the same. `losing` are those.
 */
export function tabsIn(folder, tabs, cards, needsChat = () => false) {
  const its = tabs.filter(({ at }) => {
    const own = folderOf(at, cards)
    return own && keyOf(own) === keyOf(folder)
  })
  const holds = ({ unsaved, runs }) => Boolean(unsaved || runs)
  const staying = its.filter((tab) => holds(tab) && !needsChat(tab.at))
  return { its, staying, going: its.filter((tab) => !staying.includes(tab)), losing: its.filter((tab) => holds(tab) && needsChat(tab.at)) }
}

/** What the person reads before a project goes, as [key of the text, its values]. `chats` are as above, and `tabs` says how many there are of each. */
export function linesOf({ folder, chats, tabs: { going, staying, losing } }) {
  const all = chats.flatMap(({ card, family }) => [card, ...family])
  const busy = chats.filter(({ card, family }) => [card, ...family].some(works))
  // Several chats can work in one copy.
  const copies = new Set(all.filter((card) => card.copy_of && !card.gone).map((card) => keyOf(card.folder)))
  return [
    chats.length && ['chats', { n: chats.length }],
    all.length > chats.length && ['family', { n: all.length - chats.length }],
    going && [chats.length ? 'tabsToo' : 'tabs', {}],
    losing && ['losing', { n: losing }],
    staying && ['staying', { n: staying }],
    busy.length && (busy.length > 1 ? ['allBusy', { n: busy.length }] : ['busy', { title: busy[0].card.title }]),
    copies.size && ['copies', { n: copies.size }],
    ['folder', { folder }],
  ].filter(Boolean)
}

/**
 * Removes each chat after its helpers and side chats, with `remove(id)`. One that is refused stays, and so does the chat of a helper that
 * is refused, but the others go. { gone: ids in the order they went, stayed: [{ title, why }], n }. `n` is how many chats went, or, if
 * each of them stayed, how many of their helpers.
 */
export async function takeAway(chats, remove) {
  const [gone, stayed] = [[], []]
  for (const { card, family } of chats) {
    try {
      for (const { id } of [...family, card]) {
        await remove(id)
        gone.push(id)
      }
    } catch (error) {
      stayed.push({ title: card.title, why: error.message ?? error })
    }
  }
  return { gone, stayed, n: chats.length - stayed.length || gone.length }
}
