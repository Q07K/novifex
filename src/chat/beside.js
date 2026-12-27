// What is open next to a chat, for the model: a short list at the end of a message of the person. Without it, the model does
// not know that "the page over there" exists. It is a piece like the others, so the person can see it in their message.
import { toText } from '../pieces.js'
import { OPEN as TITLE, fromText } from './said.js'

/** The list goes along with many messages, so it stays short. What is in view comes first. */
const MOST = 8

const short = (text, most = 160) => (text.length > most ? `${text.slice(0, most)}…` : text)

/** pages: [{ tab, address, seen }], terminals: [{ number, name, own, seen }], files and canvases: [{ path, seen }]. "" for nothing. */
export function linesOf({ pages = [], terminals = [], files = [], canvases = [], changes = null }) {
  const all = [
    ...pages.map(({ tab, address, seen }) => [seen, `browser tab ${tab}: ${short(address)}`, 'browser_look']),
    ...terminals.map(({ number, name, own, seen }) => [seen, `terminal ${number}${own ? ', which you opened' : ''}: ${short(name)}`, 'terminal_look']),
    ...canvases.map(({ path, seen }) => [seen, `canvas: ${path || 'a design without a file'}`, 'canvas_look']),
    ...files.map(({ path, seen }) => [seen, `file: ${path}`, 'read']),
    ...(changes ? [[changes.seen, 'the list of changed files', '']] : []),
  ].toSorted((a, b) => Boolean(b[0]) - Boolean(a[0]))
  const lines = all.slice(0, MOST).map(([seen, what, tool]) => `- ${what}${seen ? ' (in view)' : ''}${tool ? ` → ${tool}` : ''}`)
  if (all.length > MOST) lines.push(`- ${all.length - MOST} more`)
  return lines.join('\n')
}

const isOurs = ({ kind }) => kind === 'open'

/** The list that the model still sees, or "" if it has none. After a summary the older messages are gone for it. */
export function lastIn(items) {
  for (const { what } of items.toReversed()) {
    if (what.summed) return ''
    const found = what.said && fromText(what.said.text).pieces.find(isOurs)
    if (found) return found.text === NOTHING ? '' : found.text
  }
  return ''
}

const NOTHING = 'Nothing is open any more.'

/** The message with the list, if that is new for the model. */
export function withBeside(text, lines, items) {
  if (lines === lastIn(items)) return text
  return `${text}\n\n${toText({ text: '', pieces: [{ kind: 'open', title: TITLE, from: '', text: lines || NOTHING }] })}`
}

/** The pieces without the list. What was open then says nothing about a message that is sent anew. */
export const withoutBeside = (pieces) => pieces.filter((one) => !isOurs(one))
