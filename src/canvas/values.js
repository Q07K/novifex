// Colours and numbers as people and models write them.

const NAMES = {
  black: '000000', white: 'ffffff', gray: '808080', grey: '808080', silver: 'c0c0c0', lightgray: 'd3d3d3', lightgrey: 'd3d3d3',
  darkgray: 'a9a9a9', darkgrey: 'a9a9a9', whitesmoke: 'f5f5f5', red: 'ff0000', crimson: 'dc143c', tomato: 'ff6347', coral: 'ff7f50',
  orange: 'ffa500', gold: 'ffd700', yellow: 'ffff00', beige: 'f5f5dc', ivory: 'fffff0', brown: 'a52a2a', green: '008000',
  lime: '00ff00', limegreen: '32cd32', lightgreen: '90ee90', darkgreen: '006400', olive: '808000', teal: '008080', turquoise: '40e0d0',
  cyan: '00ffff', skyblue: '87ceeb', lightblue: 'add8e6', steelblue: '4682b4', royalblue: '4169e1', dodgerblue: '1e90ff', blue: '0000ff',
  darkblue: '00008b', navy: '000080', indigo: '4b0082', purple: '800080', violet: 'ee82ee', lavender: 'e6e6fa', magenta: 'ff00ff',
  pink: 'ffc0cb', hotpink: 'ff69b4',
}

/** {r, g, b, a} from 0 to 1, or null for no colour at all. Throws if the text is not a colour. */
export function readColour(text) {
  const wanted = String(text).trim().toLowerCase()
  if (['none', 'transparent', ''].includes(wanted)) return null
  const parts = wanted.match(/^rgba?\(([^)]+)\)$/)?.[1].split(/[\s,/]+/).filter(Boolean)
  if (parts?.length >= 3) {
    const [r, g, b] = parts.map((part) => parseFloat(part) / (part.endsWith('%') ? 100 : 255))
    const a = parts[3] === undefined ? 1 : parseFloat(parts[3]) / (parts[3].endsWith('%') ? 100 : 1)
    if ([r, g, b, a].every((value) => value >= 0 && value <= 1)) return { r, g, b, a }
  }
  let hex = NAMES[wanted] ?? wanted.replace(/^#/, '')
  if (/^[0-9a-f]{3,4}$/.test(hex)) hex = [...hex].map((digit) => digit + digit).join('')
  if (!/^([0-9a-f]{6}|[0-9a-f]{8})$/.test(hex)) throw Error(`"${text}" is not a colour I know. Write it as #rrggbb`)
  const [r, g, b, a = 1] = hex.match(/../g).map((pair) => parseInt(pair, 16) / 255)
  return { r, g, b, a }
}

/** #rrggbb without the opacity. */
export const toHex = ({ r, g, b }) => `#${[r, g, b].map((part) => Math.round(part * 255).toString(16).padStart(2, '0')).join('')}`

/** 12, "12" or "12px". Throws if it is not a number. */
export function readNumber(value, name) {
  const found = typeof value === 'number' ? value : /^\s*-?\d*\.?\d+\s*(px)?\s*$/.test(value) ? parseFloat(value) : NaN
  if (!Number.isFinite(found)) throw Error(`${name} must be a number, not ${JSON.stringify(value)}`)
  if (Math.abs(found) > 100_000) throw Error(`${name} is too large`)
  return found
}

/** What a layer is painted with: one plain colour. */
export const paint = ({ r, g, b, a }) => ({ type: 'SOLID', color: { r, g, b, a: 1 }, opacity: a, visible: true, blendMode: 'NORMAL' })

/** The colour of a layer's fill or stroke: "#rrggbb", "none", "picture", or "mixed" for gradients and several colours. */
export function colourOf(paints) {
  const shown = paints.filter((one) => one.visible !== false)
  if (!shown.length) return 'none'
  if (shown.at(-1).type === 'IMAGE') return 'picture'
  return shown.length === 1 && shown[0].color && (shown[0].type ?? 'SOLID') === 'SOLID' ? toHex(shown[0].color) : 'mixed'
}

/** A rough count of tokens, the same as in the engine. */
export function weigh(text) {
  let plain = 0
  let other = 0
  for (const letter of text) letter.codePointAt(0) < 128 ? plain++ : other++
  return Math.ceil(plain / 4) + other
}
