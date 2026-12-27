import { piece, toText } from '../pieces.js'

// The way back from `toText` of pieces.js: what the person wrote, and the pieces they brought along.
const PIECE = /^\[(quote|file|diff|element|layer|page|error|terminal|open)((?: \| [^\n]*)?)\]\n([\s\S]*?)\n\[end\](?:\nMy comment on it: ([^\n]*(?:\n  [^\n]*)*))?(?:\n\n|$)/gm

/** The title of the list that beside.js puts at the end. rules/src/context.rs knows it, too. */
export const OPEN = 'Open in the app next to this chat when this was sent. Not a request.'

export function fromText(text) {
  const pieces = []
  // Our own list is taken off first. Its end would also be one for a line of the person such as "[diff]".
  const start = text.endsWith('\n[end]') ? text.lastIndexOf(`\n\n[open | ${OPEN}]\n`) : -1
  const list = start < 0 ? '' : text.slice(start + 2)
  const own = start < 0 ? text : text.slice(0, start)
  const take = (_, kind, head, inside, note = '') => {
    const [title = '', from = ''] = head.split(' | ').slice(1)
    pieces.push({ id: String(pieces.length), kind, title, from, text: inside, note: note.replaceAll('\n  ', '\n') })
    return ''
  }
  const rest = own.replace(PIECE, take)
  list.replace(PIECE, take)
  return { text: rest.trim(), pieces }
}

/** Words of the chat as a piece. Its first words say more than any name for it. */
export function quoteOf(text, from) {
  const words = text.replace(/\s+/g, ' ').trim()
  return piece({ kind: 'quote', title: words.length > 60 ? `${words.slice(0, 60).trimEnd()}…` : words, from, text })
}

/** The end of the last line begins no new one. */
export const linesOf = (text) => (text ? text.replace(/\n$/, '').split('\n').length : 0)

/** The name of the skill or command that a message starts with, or ''. A place may stand before it, as in "my:review".
 * The start of a path is no name. */
export const skillIn = (text) => /^\s*\/((?:[\p{L}\p{N}_-]+:)?[\p{L}\p{N}_-]+)(?=\s|$)/u.exec(text)?.[1] ?? ''

/** A message as the model gets it. A skill is only found at the very start. */
export function textOf({ text, pieces }) {
  if (!text.startsWith('/')) return toText({ text, pieces })
  return [text.trim(), toText({ text: '', pieces })].filter(Boolean).join('\n\n')
}
