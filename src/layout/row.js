// The rules of a row of tabs: which ones are chosen together, where they go, and how wide they stay while somebody closes one after the
// other. They follow Chrome. Nothing here knows the screen, so it can be tested without one. Tabs are their ids.

/** The sizes of a tab, in pixels. Below `LEAST` the row can be scrolled instead. The shown one always has a place for its `×`. */
export const [GAP, MOST, LEAST, SHOWN] = [6, 232, 64, 88]

/** The first two letters of a title, for a tab without room for more. Marks and pictures are left out, unless there is nothing else. */
export function twoOf(title) {
  const two = (text) => /^(\s*\S\p{M}*){1,2}/u.exec(text)?.[0].trim() ?? ''
  return two(title.normalize('NFC').replace(/[^\p{L}\p{M}\p{N}\s]\p{M}*/gu, '')) || two(title)
}

/**
 * What a press on a tab does to { active, chosen, anchor }. `chosen` always has the shown tab in it. With Shift, all from the `anchor`
 * to this one are chosen; that is the tab that was pressed last without Shift. With Ctrl, one more or one less.
 */
export function choose(tabs, { active, chosen, anchor }, id, { shift = false, ctrl = false } = {}) {
  if (shift) {
    const from = tabs.includes(anchor) ? anchor : active
    const [a, b] = [tabs.indexOf(from), tabs.indexOf(id)].sort((x, y) => x - y)
    const range = tabs.slice(a, b + 1)
    return { active: id, chosen: ctrl ? tabs.filter((one) => chosen.includes(one) || range.includes(one)) : range, anchor: from }
  }
  if (!ctrl) return { active: id, chosen: [id], anchor: id }
  if (!chosen.includes(id)) return { active: id, chosen: tabs.filter((one) => one === id || chosen.includes(one)), anchor: id }
  if (chosen.length < 2) return { active, chosen, anchor }
  const rest = chosen.filter((one) => one !== id)
  const shown = active === id ? rest[0] : active
  return { active: shown, chosen: rest, anchor: anchor === id ? shown : anchor }
}

/** Those of the row that a press on `id` moves or closes, in the order of the row. */
export const withIt = (tabs, chosen, id) => (chosen.length > 1 && chosen.includes(id) ? tabs.filter((one) => chosen.includes(one)) : [id])

/** The row after `moving` were let go before the tab `before`, or at its end. They come together there, in the order they are given in. */
export function together(tabs, moving, before = '') {
  const n = tabs.includes(before) ? tabs.indexOf(before) : tabs.length
  const rest = (some) => some.filter((one) => !moving.includes(one))
  return [...rest(tabs.slice(0, n)), ...moving, ...rest(tabs.slice(n))]
}

/** What stays chosen when some tabs have gone. `active` is the shown tab after that. */
export function leftOf(tabs, { chosen, anchor }, active) {
  const left = chosen.filter((id) => tabs.includes(id))
  return { chosen: left.includes(active) ? left : [active], anchor: tabs.includes(anchor) ? anchor : active }
}

/** The tab that shows after some have `gone`: the same one, or the first of those chosen with it, or the next that is left, or the last. */
export function nextOf(tabs, { active, chosen }, gone) {
  const left = tabs.filter((id) => !gone.includes(id))
  if (left.includes(active)) return active
  return left.find((id) => chosen.includes(id)) ?? tabs.slice(tabs.indexOf(active)).find((id) => left.includes(id)) ?? left.at(-1) ?? ''
}

/**
 * The widths of the tabs that are left when number `n` of the `widths` closes, so that the next `×` comes to lie where the mouse is.
 * The next tab takes the place and the width of the closed one. After the last there is no next one: then all others share its room.
 * `shown` is the number of the shown tab among those that are left. `room` is what they leave free at the end.
 */
export function keep(widths, n, shown) {
  const left = widths.filter((_, i) => i !== n)
  const sum = (all) => all.reduce((a, b) => a + b, 0)
  if (n < left.length) return { widths: left.map((width, i) => (i === n ? widths[n] : width)), room: 0 }
  if (!left.length) return { widths: [], room: 0 }
  const all = sum(widths) + GAP
  const even = Math.min(MOST, all / left.length)
  const narrow = even < SHOWN && left.length > 1
  const own = left.map((_, i) => (narrow ? (i === shown ? SHOWN : (all - SHOWN) / (left.length - 1)) : even))
  return { widths: own, room: Math.max(0, all - sum(own)) }
}
