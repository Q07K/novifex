// Finds colours in the text of a model. That text never becomes a style itself: a colour is read into numbers, and the
// style is written anew from these.

const HEX = /^#(?:[\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i
const CALL = /^(?:(rgb|hsl)a?|(oklch))\(([^()\n]*)\)$/i
const PART = /^([+-]?(?:\d+(?:\.\d+)?|\.\d+))(%|deg|grad|rad|turn)?$/i
const TURNS = { deg: 1, grad: 0.9, rad: 180 / Math.PI, turn: 360 }

/** Each part of a colour: the largest value, what a % of it means, and the unit in the style. */
const SCALES = {
  rgb: [{ most: 255 }, { most: 255 }, { most: 255 }],
  hsl: [{ angle: true }, { most: 100, unit: '%' }, { most: 100, unit: '%' }],
  // More colour than 0.5 does not exist. 100% means 0.4.
  oklch: [{ most: 1 }, { most: 0.5, whole: 0.4 }, { angle: true }],
}
const ALPHA = { most: 1 }

const short = (number) => Number(number.toFixed(3))

/** The number of one part, or NaN. */
function read(text, { angle, most, whole = most }) {
  if (/^none$/i.test(text)) return 0
  const [, digits, unit = ''] = PART.exec(text) ?? []
  const number = Number(digits)
  if (angle) return unit === '%' ? NaN : short((((number * TURNS[unit.toLowerCase() || 'deg']) % 360) + 360) % 360)
  if (unit && unit !== '%') return NaN
  return short(Math.min(most, Math.max(0, unit ? (number / 100) * whole : number)))
}

function write(name, numbers, alpha) {
  if (![...numbers, alpha].every(Number.isFinite)) return ''
  const parts = numbers.map((number, n) => `${number}${SCALES[name][n].unit ?? ''}`)
  return `${name}(${parts.join(' ')}${alpha < 1 ? ` / ${alpha}` : ''})`
}

/** `#1494AB`, `rgb(…)`, `hsl(…)` or `oklch(…)` as a colour for a style, or '' for anything else. */
export function colourIn(text) {
  // "$" also fits before a line end.
  if (text.includes('\n')) return ''
  if (HEX.test(text)) {
    const signs = text.length < 6 ? [...text.slice(1)].map((sign) => sign + sign) : text.slice(1).match(/../g)
    const [r, g, b, a = 255] = signs.map((pair) => parseInt(pair, 16))
    return write('rgb', [r, g, b], short(a / 255))
  }
  const [, old, fresh, inside] = CALL.exec(text) ?? []
  if (inside === undefined) return ''
  const name = (old ?? fresh).toLowerCase()
  // The older way has commas everywhere, the newer one only a "/" before the alpha.
  const [parts, alpha, more] = inside.includes(',') ? [inside.split(',').slice(0, 3), ...inside.split(',').slice(3)] : [inside.split('/')[0].trim().split(/\s+/), ...inside.split('/').slice(1)]
  if (parts.length !== 3 || more !== undefined || (fresh && inside.includes(','))) return ''
  return write(name, parts.map((part, n) => read(part.trim(), SCALES[name][n])), alpha === undefined ? 1 : read(alpha.trim(), ALPHA))
}

/** A text cut at each #rrggbb in it. The colours are at the odd places. */
export const partsWithColours = (text) => text.split(/(?<![\w&#/.-])(#[\da-f]{6})(?![\w-])/i)
