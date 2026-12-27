// Writes what a person points at as a few lines a model can use.
import { titleOf } from '../browser/element.js'
import { piece } from '../pieces.js'
import { STYLES } from './heard.js'

/** Roughly what the engine counts: four Latin letters are a token, and so is one Korean letter. */
export const weight = (text) => {
  const other = [...text].filter((sign) => sign > '\x7f').length
  return Math.ceil((text.length - other) / 4) + other
}
const HEAVIEST = 280

export const toHex = (color) => {
  const parts = /^rgba?\((\d+), (\d+), (\d+)(?:, ([\d.]+))?\)$/.exec(color)
  if (!parts || (parts[4] !== undefined && Number(parts[4]) < 1)) return parts && Number(parts[4]) === 0 ? '' : color
  return `#${parts.slice(1, 4).map((n) => Number(n).toString(16).padStart(2, '0')).join('')}`
}

const DULL = /^(|none|normal|auto|block|inline|0px|0px none .*|start)$/

function styles(element) {
  const pairs = STYLES.filter((name) => name !== 'width').map((name) => {
    const value = (element.styles[name] ?? '').replace(/rgba?\([^)]*\)/g, (color) => toHex(color))
    return [name, name === 'font-family' ? value.split(',')[0] : value]
  })
  return pairs.filter(([, value]) => !DULL.test(value)).map(([name, value]) => `${name}: ${value}`).join('; ')
}

function lines(element, most, full) {
  const text = element.text.length > most ? `${element.text.slice(0, most)}…` : element.text
  const { width, height } = element.box
  return [element.selector, full && element.tag, text && `text: ${text}`, full && `styles: ${styles(element)}`, `size: ${width} x ${height} px`].filter(Boolean).join('\n')
}

/** At most 300 tokens, however many elements there are. */
export function describe(elements) {
  for (const full of [true, false])
    for (let most = 200; most > 0; most -= 40) {
      const text = elements.map((element) => lines(element, most, full)).join('\n\n')
      if (weight(text) <= HEAVIEST) return text
    }
  return elements.map((element) => element.selector.slice(0, 120)).join('\n')
}

/** One piece with one comment for all of them. `from` says where the first one is written. */
export const pointedPiece = (elements, from, note) => piece({ kind: 'element', title: titleOf(elements.map(({ tag, text }) => ({ tag: /^<([\w-]+)/.exec(tag)?.[1] ?? '', name: text.length > 30 ? `${text.slice(0, 30)}…` : text }))), from, text: describe(elements), note })

export const findingLine = ({ line, text }) => (line > 0 ? `line ${line}: ${text}` : text)
