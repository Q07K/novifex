// The keys of a menu. The browser itself only knows Tab, Enter and Escape in a list of buttons.

// Decomposed, the first sign of a Korean word is the letter on its key.
const first = (text) => text.trim().normalize('NFKD')[0]?.toLowerCase()

/** The place that a key leads to in a list of names, or -1. A letter leads to the next name that begins with it. */
export function placeFor(key, now, names) {
  const moves = { ArrowDown: now + 1, ArrowUp: Math.max(now, 0) - 1, Home: 0, End: -1 }
  if (key in moves) return (moves[key] + names.length) % names.length
  if (key.length > 1 || key === ' ') return -1
  const after = names.map((_, n) => (now + 1 + n) % names.length)
  return after.find((n) => first(names[n]) === first(key)) ?? -1
}

/** For `keydown` on a list of buttons. */
export function moveIn(event) {
  if (event.ctrlKey || event.altKey || event.metaKey) return
  const all = [...event.currentTarget.querySelectorAll('button:not(:disabled)')]
  const goal = all[placeFor(event.key, all.indexOf(document.activeElement), all.map((button) => button.textContent))]
  if (!goal) return
  event.preventDefault()
  goal.focus()
}
