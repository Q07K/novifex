// Where everything stands in the bar, and in which order the rows come. Nothing here knows the screen.
import { ORDER } from './colours.js'

/** How full it is, as the ring, the title and the tab say it. null while nobody knows the size. */
export const partOf = ({ used, window }) => (window ? Math.min(100, Math.round((100 * used) / window)) : null)

/**
 * The bar in percent of its length: { parts: [{ kind, tokens, from, size }], reserve: { from, size }, marks: { clears, sums }, free }.
 * Without a known size, the parts fill it. `free` is what is left in tokens before the room for the reply.
 */
export function barOf({ used, window, reserve, clears_at, sums_at, parts }) {
  const whole = Math.max(window, used, 1)
  const share = (tokens) => (100 * tokens) / whole
  let end = 0
  const row = ORDER.flatMap((kind) => parts.filter((part) => part.kind === kind)).map(({ kind, tokens }) => {
    const from = share(end)
    end += tokens
    return { kind, tokens, from, size: share(tokens) }
  })
  const kept = window ? Math.min(reserve, window - Math.min(used, window)) : 0
  return {
    parts: row,
    reserve: { tokens: kept, from: share(window - kept), size: share(kept) },
    marks: { clears: window && clears_at ? share(clears_at) : null, sums: window && sums_at ? share(sums_at) : null },
    free: Math.max(0, window - used - kept),
  }
}

/** The rows by size. While the person reads in one (`stay`), the others keep their places and new ones come last. */
export function inOrder(parts, before, stay) {
  if (!stay) return parts
  const place = (kind) => (before.includes(kind) ? before.indexOf(kind) : before.length)
  return [...parts].sort((a, b) => place(a.kind) - place(b.kind))
}
