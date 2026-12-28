// How much the model thinks before it answers. Only rules, so that they can be tested without a screen.

/** From little to much, as the engine names them. '' is what the model server does by itself. */
export const LEVELS = ['low', 'medium', 'high', 'xhigh']

/** Whether the model can be told. Most servers do not say, and then a refusal tells it. `said` is one of `seen` in models/check.js, `saved` the model it was asked about. */
export const canChoose = (said, model, saved) => !(said?.report?.efforts === false && model === (saved ?? ''))

/** The level after a key of the arrows, or undefined for other keys. */
export function levelAfter(key, level) {
  const at = LEVELS.indexOf(level)
  const goal = { ArrowRight: at + 1, ArrowUp: at + 1, ArrowLeft: at - 1, ArrowDown: at - 1, Home: 0, End: LEVELS.length - 1 }[key]
  return goal === undefined ? undefined : LEVELS[Math.max(0, Math.min(LEVELS.length - 1, goal))]
}

/**
 * What a change costs: the server reads the whole chat again. null while it has read nothing.
 * { tokens, time, moved, maybe }: `time` in milliseconds or null if nobody knows how fast it reads, `moved` if the next message already costs it,
 * `maybe` if the server has read the chat with this level before. It may still have that, but nobody can ask it.
 */
export function costOf({ used, effort = '', earlier = [], speed }, level) {
  const moved = effort !== level
  return used ? { tokens: used, time: speed ? (1000 * used) / speed : null, moved, maybe: moved && earlier.includes(level || null) } : null
}
