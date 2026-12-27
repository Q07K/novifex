// What is the same for comments on layers and on elements of a page. Only rules, so that they can be tested without a screen.

/** What a chat said stays short here. The rest is in the chat. */
const LONGEST_ANSWER = 1500

const GAP = 8
/** Keeps one side of a box inside of a room. */
const keep = (value, length, most) => Math.max(GAP, Math.min(value, most - length - GAP))
export const keepIn = ({ x, y }, box, room) => ({ x: keep(x, box.width, room.width), y: keep(y, box.height, room.height) })

/**
 * Where a box of this size goes: beside, below or above what the person looks at, so that it covers neither. If it fits
 * nowhere, it stands next to the pin.
 */
export function placeNear(pin, target, box, room) {
  const fits = ({ x, y }) => x >= GAP && y >= GAP && x + box.width <= room.width - GAP && y + box.height <= room.height - GAP
  const at = { x: keep(pin.x - box.width / 2, box.width, room.width), y: keep(pin.y - 12, box.height, room.height) }
  const right = Math.max(target.x + target.width, pin.x + 28) + GAP
  const all = [
    { x: right, y: at.y },
    { x: Math.min(target.x, pin.x) - box.width - GAP, y: at.y },
    { x: at.x, y: Math.max(target.y + target.height, pin.y) + GAP },
    { x: at.x, y: Math.min(target.y, pin.y - 28) - box.height - GAP },
    { x: pin.x + 28 + GAP, y: at.y },
    { x: pin.x - box.width - GAP, y: at.y },
  ]
  return all.find(fits) ?? { x: keep(pin.x + 28 + GAP, box.width, room.width), y: at.y }
}

/** What the person wrote since a model answered last, or since the entry `last` that is on its way already. */
export const unanswered = (entries, last) => entries.slice(entries.findLastIndex(({ agent, id }) => agent || id === last) + 1)

/** The entries with the answer to all up to `last`. What the person has added since then still waits for one. */
export function answered(entries, last, answer) {
  const place = entries.findIndex(({ id }) => id === last)
  if (place < 0) return [...entries, answer]
  // After an earlier answer to the same words, if there is one.
  const next = entries.findIndex(({ agent }, n) => n > place && !agent)
  return entries.toSpliced(next < 0 ? entries.length : next, 0, answer)
}

/**
 * The entries after the person has changed their words in the message box from `old` to `text`. Several entries stand there
 * as one, so they become one here, too. Gives {entries, last}, with the id of the last entry that was in the box.
 */
export function reworded(entries, last, old, text) {
  const end = entries.findIndex(({ id }) => id === last) + 1
  for (let start = end - 1; text.trim() && start >= 0 && !entries[start].agent; start--) {
    if (entries.slice(start, end).map((one) => one.text).join('\n') !== old) continue
    const one = { ...entries[start], text }
    return { entries: entries.toSpliced(start, end - start, one), last: one.id }
  }
  return { entries, last }
}

/** A piece with the number of its pin. */
export const numbered = (piece, n) => ({ ...piece, title: `${n}. ${piece.title}` })

/** Where the person sent this in the chat, or -1. More may stand in the same message. */
export const placeOf = (items, message) => items.findLastIndex(({ what }) => what.said?.text.includes(message))

/**
 * The last words of the model about this message, or ''. A message that the person sends while the model works belongs to
 * the same work. One that they send after the model has finished or stopped is another matter.
 */
export function answerTo(items, message) {
  const from = placeOf(items, message)
  let words = ''
  let isOver = false
  for (const { what } of from < 0 ? [] : items.slice(from + 1)) {
    if (what.said && isOver) break
    if (what.replied) {
      words = what.replied.text.trim() || words
      isOver = !what.replied.calls.length
    } else if (what.failed || (what.cut && what.cut.why !== 'length')) isOver = true
  }
  return words.length > LONGEST_ANSWER ? `${words.slice(0, LONGEST_ANSWER).trimEnd()}…` : words
}
