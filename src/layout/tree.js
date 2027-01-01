// How the panes of a window share the space: a tree. Its leaves hold tabs, and its forks cut the space in two.
// leaf: { id, tabs: [id of a tab], active: id of a tab, chosen, anchor }     fork: { id, dir: 'row' or 'column', at: 0.5, a, b }
// `chosen` and `anchor` say which tabs are chosen together, see row.js. They are not kept in the settings.
// Nothing here knows the screen, so it can be tested without one.

export const MOST = 4
/** A pane smaller than this is of no use. */
export const LEAST = { w: 280, h: 160 }
/** The buttons of the window take 144px of the row of tabs in the upper right corner. With this much more, one tab fits beside them. */
export const CORNER = 96

const inside = (value, from, to) => Math.min(Math.max(value, from), to)

export const leaf = (tabs = [], active = tabs.at(-1) ?? '') => ({ id: crypto.randomUUID(), tabs, active, chosen: [], anchor: '' })
export const leaves = (node) => (node.tabs ? [node] : [...leaves(node.a), ...leaves(node.b)])

/** Which half of a fork has the corner. */
const halves = (node, corner) => (node.dir === 'row' ? [0, corner] : [corner, 0])

/** The space that this part of the tree needs. `corner` is what the pane in the upper right corner needs more. */
export function least(node, corner = 0) {
  if (node.tabs) return { ...LEAST, w: LEAST.w + corner }
  const [one, two] = halves(node, corner)
  const [a, b] = [least(node.a, one), least(node.b, two)]
  return node.dir === 'row' ? { w: a.w + b.w, h: Math.max(a.h, b.h) } : { w: Math.max(a.w, b.w), h: a.h + b.h }
}

/** Where every leaf and every fork is inside `box`: {x, y, w, h}. The box must hold what `least` says. A fork can be cut between `from` and `to`. */
export function place(node, box, corner = 0) {
  if (node.tabs) return { leaves: [{ leaf: node, box }], forks: [] }
  const long = node.dir === 'row' ? 'w' : 'h'
  const [mine, other] = halves(node, corner)
  const [from, to] = [least(node.a, mine)[long], box[long] - least(node.b, other)[long]]
  const first = Math.round(inside(box[long] * node.at, from, to))
  const [a, b] = [{ ...box, [long]: first }, { ...box, [long]: box[long] - first }]
  b[node.dir === 'row' ? 'x' : 'y'] += first
  const [one, two] = [place(node.a, a, mine), place(node.b, b, other)]
  return { leaves: [...one.leaves, ...two.leaves], forks: [{ fork: node, box, first, from, to }, ...one.forks, ...two.forks] }
}

const dirOf = (side) => (side === 'left' || side === 'right' ? 'row' : 'column')

/** Whether a leaf of this size can be cut in two. */
export const roomFor = (side, box, corner = 0) => (dirOf(side) === 'row' ? box.w >= 2 * LEAST.w + corner : box.h >= 2 * LEAST.h)

/** What a chat takes with its margins and with what lies around its page, and what questions beside it need at least. */
const [CHAT, ASIDE] = [752, 368]
/** The share of a pane this wide that a chat keeps when the questions beside it get a pane too, or 0 if it became narrower. */
export const shareFor = (w) => (w < CHAT + ASIDE ? 0 : 1 - Math.min(w - CHAT, 440) / w)

/** Puts `fresh` at one side of a leaf: 'left', 'right', 'top' or 'bottom'. `at` is where the line is. Returns the new tree. */
export function split(node, id, side, fresh, at = 0.5) {
  if (!node.tabs) {
    node.a = split(node.a, id, side, fresh, at)
    node.b = split(node.b, id, side, fresh, at)
    return node
  }
  if (node.id !== id) return node
  const [a, b] = side === 'left' || side === 'top' ? [fresh, node] : [node, fresh]
  return { id: crypto.randomUUID(), dir: dirOf(side), at, a, b }
}

/** Takes a leaf away. Its neighbour gets the space. The last leaf stays. */
export function without(node, id) {
  if (node.tabs) return node
  if (node.a.id === id) return node.b
  if (node.b.id === id) return node.a
  node.a = without(node.a, id)
  node.b = without(node.b, id)
  return node
}

/** The panes and lines without what is in them, for `regrow`. */
export const shapeOf = (node) => (node.tabs ? { id: node.id } : { ...node, a: shapeOf(node.a), b: shapeOf(node.b) })

const idsIn = (shape) => (shape.a ? [...idsIn(shape.a), ...idsIn(shape.b)] : [shape.id])
const forks = (node) => (node.a ? [node, ...forks(node.a), ...forks(node.b)] : [])
/** Puts the lines of a shape where they are now in the tree. */
export const takeLines = (shape, root) => forks(shape).forEach((line) => (line.at = forks(root).find(({ id }) => id === line.id)?.at ?? line.at))
/** Whether all panes of the tree are in this shape. */
export const isPartOf = (shape, root) => leaves(root).every(({ id }) => idsIn(shape).includes(id))

/**
 * The tree as it was when it had this shape, with the panes that are left and with the lines where they are now. Panes that went meanwhile
 * are there again, but empty. If none went, or if new ones were made, it stays as it is.
 */
export function regrow(shape, root) {
  const now = new Map(leaves(root).map((pane) => [pane.id, pane]))
  if (idsIn(shape).every((id) => now.has(id)) || !isPartOf(shape, root)) return root
  const lines = new Map(forks(root).map(({ id, at }) => [id, at]))
  const old = (node) => (node.a ? { ...node, at: lines.get(node.id) ?? node.at, a: old(node.a), b: old(node.b) } : now.get(node.id) ?? { ...leaf(), id: node.id })
  return old(shape)
}

/** The tree as plain data for the settings. `at` gives what a tab shows. */
export function pack(node, at) {
  if (node.tabs) return { tabs: node.tabs.map(at), active: node.tabs.indexOf(node.active) }
  return { dir: node.dir, at: Math.round(node.at * 1000) / 1000, a: pack(node.a, at), b: pack(node.b, at) }
}

/**
 * The other way round. The data may be old or broken: `fine(at)` says which tabs can be shown, and panes without any
 * are left out. Returns { root, tabs: [{ id, at }] }, or null if nothing is left.
 */
export function unpack(data, fine) {
  const tabs = []
  let count = 0
  const read = (node) => {
    if (Array.isArray(node?.tabs)) {
      const mine = node.tabs.map((at) => ({ id: crypto.randomUUID(), at, fine: fine(at) }))
      const kept = mine.filter((tab) => tab.fine)
      if (!kept.length || ++count > MOST) return null
      tabs.push(...kept.map(({ id, at }) => ({ id, at })))
      const active = mine[node.active]?.fine ? mine[node.active] : kept[0]
      return leaf(kept.map((tab) => tab.id), active.id)
    }
    if (!node?.a || !node.b) return null
    const [a, b] = [read(node.a), read(node.b)]
    if (!a || !b) return a ?? b
    return { id: crypto.randomUUID(), dir: node.dir === 'column' ? 'column' : 'row', at: inside(Number(node.at) || 0.5, 0.1, 0.9), a, b }
  }
  const root = read(data)
  return root && { root, tabs }
}
