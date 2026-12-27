// What the model gets of an element that the person picked. All of it comes from the page.
import { piece } from '../pieces.js'

/**
 * Tokens, roughly as rules/src/context.rs counts them. The place in the code is worth more than what it costs: without it,
 * the model reads and searches files for thousands of tokens.
 */
const MOST = 400
export const weigh = (text) => [...text].reduce((sum, letter) => sum + (letter < '\x80' ? 0.25 : 1), 0)

function fit(text, budget) {
  let end = 0
  for (const letter of text) {
    budget -= weigh(letter)
    if (budget < 0) return `${text.slice(0, end)}…`
    end += letter.length
  }
  return text
}

const line = (text) => text.replace(/\s+/g, ' ').trim()
/** Without the marks that frame a piece in the message. */
const bare = (text) => line(text.replace(/[[\]|]/g, ' '))

/** `button "Save"` */
export function nameOf({ tag, role, name }) {
  const plain = bare(name)
  return `${bare(role || tag)}${plain ? ` "${plain}"` : ''}`
}

/** The names of several, short enough for a title. */
export const titleOf = (elements) => fit(elements.map(nameOf).join(', '), 60)

/** `src/Cart.vue:12`, for a place in the code as drive.js gives it, or '' */
export const whereOf = (place) => (place?.file ? bare(`${place.file}${place.line ? `:${place.line}` : ''}`) : '')
/** The place and what stands there, as a search through files shows it. */
const foundAt = (place) => [whereOf(place), place?.code].filter(Boolean).join(': ')

/** One piece with one comment for all of them. The more there are, the less there is of each. */
export function elementPiece(picked, url, note = '') {
  const title = titleOf(picked)
  const from = picked.length === 1 ? fit(whereOf(picked[0].written), 50) : ''
  const share = (budget) => budget / picked.length
  const about = (element, n) => [
    [picked.length > 1 ? `${n + 1}. Selector` : 'Selector', fit(element.selector, share(60))],
    ['File', fit(foundAt(element.written), share(80))],
    ['Component', fit((element.names ?? []).map(bare).join(' in '), share(30))],
    ['Used in', fit(foundAt(element.used), share(80))],
    ['Text', fit(element.text, share(110))],
    ['Size', element.size],
    ['Styles', fit(element.styles, share(80))],
  ]
  const lines = [["Page in the app's browser", fit(url, 30)], ...picked.flatMap(about)]
  const text = lines.filter(([, value]) => value).map(([name, value]) => `${name}: ${line(value)}`).join('\n')
  return piece({ kind: 'element', title, from, text: fit(text, MOST - weigh(title + from) - 2), note })
}
