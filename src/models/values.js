// What the engine makes of the values in the settings. The rules live in the engine; these copies only show them.

/** The window that chats use: `wanted` by the person, `found` at the server. Both can be missing. */
export function usedWindow(wanted, found) {
  if (wanted && found) return Math.min(wanted, found)
  return wanted || found || 8192
}

/** context.rs: the tokens at which older results go and older messages are summed up. `compact`: the person wants it earlier. */
export function startsAt(window, compact) {
  const size = Math.min(window, compact || window)
  const usable = size - Math.min(Math.floor(size / 4), 8000)
  return { clears: Math.floor(usable * 0.75), sums: Math.floor(usable * 0.88) }
}

/** The engine takes no smaller window, see Limits in context.rs, and no model has a larger one. Empty: the server decides. */
export const windowFits = (typed) => typed === '' || (Number.isInteger(typed) && typed >= 4096 && typed <= 1e7)

/** How many requests a server gets at the same time. Empty: one. */
export const atOnceFits = (typed) => typed === '' || (Number.isInteger(typed) && typed >= 1 && typed <= 64)

/** context.rs: a rough number of tokens. */
export function tokens(text) {
  const letters = [...text]
  const plain = letters.filter((c) => c.codePointAt(0) < 128).length
  return Math.ceil(plain / 4) + letters.length - plain
}

/** memory.rs: the notes as the model gets them, whether all of them fit, and the tokens of what is sent. */
export function notesForModel(notes) {
  const text = notes.map((note) => `- ${note.name}: ${note.text.trim()}`).join('\n')
  const bytes = new TextEncoder().encode(text).length
  const share = 4000 / Math.max(bytes, 4000)
  return { tokens: Math.ceil(tokens(text) * share), fits: share === 1, share }
}

/** memory.rs: the file name of a note. */
export const noteName = (name) =>
  [...name.trim()].map((c) => (/[\p{Alphabetic}\p{N}]/u.test(c) ? c : '-')).slice(0, 60).join('').replace(/^-+|-+$/g, '').toLowerCase()

/** These would replace what the app itself sends. */
const OWN = ['model', 'messages', 'tools', 'stream', 'stream_options', 'max_tokens']

/** Extra fields as typed → { value } or { error: "json" | "object" | "own", name }. */
export function readExtra(text) {
  if (!text.trim()) return { value: null }
  let value
  try {
    value = JSON.parse(text)
  } catch {
    return { error: 'json' }
  }
  if (!value || typeof value !== 'object' || Array.isArray(value)) return { error: 'object' }
  const name = OWN.find((key) => key in value)
  return name ? { error: 'own', name } : { value: Object.keys(value).length ? value : null }
}
