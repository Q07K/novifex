// From an element of a page to the line of code that it came from. What frameworks keep about an element differs: some
// know the line, some only a place in the file that was built, and some only the file. The page can write anything there,
// so an answer is only a hint, but it saves the model a search through the whole project.

const DIGITS = Object.fromEntries([...'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'].map((letter, n) => [letter, n]))

/** The numbers in one segment of a source map. */
function numbersIn(segment) {
  const out = []
  let value = 0
  let shift = 0
  for (const letter of segment) {
    const digit = DIGITS[letter]
    value += (digit & 31) * 2 ** shift
    shift += 5
    if (digit & 32) continue
    out.push(value % 2 ? -Math.floor(value / 2) : value / 2)
    value = shift = 0
  }
  return out
}

/** The place in the written file for one in the built file: { file, text, line } or null. Lines and columns count from 1. */
export function original(map, line, column) {
  const part = map.sections?.findLast(({ offset }) => offset.line < line - 1 || (offset.line === line - 1 && offset.column < column))
  if (part) return original(part.map, line - part.offset.line, line - 1 === part.offset.line ? column - part.offset.column : column)
  let [file, row] = [0, 0]
  let found = null
  for (const [n, segments] of (map.mappings ?? '').split(';', line).entries()) {
    let at = 0
    for (const segment of segments.split(',')) {
      const [moved = 0, files, rows] = numbersIn(segment)
      at += moved
      if (files === undefined) continue
      file += files
      row += rows
      if (n === line - 1 && (at < column || !found)) found = { file, row }
    }
  }
  return found && { file: `${map.sourceRoot ?? ''}${map.sources[found.file] ?? ''}`, text: map.sourcesContent?.[found.file] ?? '', line: found.row + 1 }
}

/** The page chooses what is read here, so all of it takes one way through the text, and there is an end to its length. */
const LONGEST = 500_000

/** Comments and scripts become spaces, so that the lines still count. One without an end goes on to the end, as in a browser. */
function withoutCode(text) {
  let out = ''
  let at = 0
  let ends = -1
  for (const { 0: start, 1: tag, index } of text.matchAll(/<!--|<(script|style)(?=[\s>])/g)) {
    if (index < at) continue
    // One that closes itself has nothing in it. Many tags without an end share the next one, so it is looked for once.
    if (ends < index) ends = (text.indexOf('>', index) + 1 || Infinity) - 1
    if (tag && text[ends - 1] === '/') continue
    const close = tag ? `</${tag}>` : '-->'
    const end = text.indexOf(close, index + start.length)
    const next = end < 0 ? text.length : end + close.length
    out += text.slice(at, index) + text.slice(index, next).replace(/[^\n]/g, ' ')
    at = next
  }
  return out + text.slice(at)
}

const flat = (text) => text.replace(/\s+/g, ' ').trim()

const plain = (name) => name.replace(/-/g, '').toLowerCase()

/**
 * The line of a template where this element is written, or 0 if none or several could be it. `element` is { tag, given,
 * words }, with its attributes and its text. For a component, `tag` is its name and `given` is null: what it is given does
 * not have to show in the page.
 */
export function lineIn(text, { tag, given, words }) {
  if (text.length > LONGEST) return 0
  const isIt = (name) => (given ? name === tag : /[A-Z-]/.test(name) && plain(name) === plain(tag))
  const bare = withoutCode(text)
  const classes = (value) => flat(value ?? '').split(' ').filter(Boolean)
  const found = []
  let [line, counted] = [1, 0]
  for (const { 1: name, 2: inside, 3: after, index } of bare.matchAll(/<([a-zA-Z][\w-]*)((?:"[^"]*"|'[^']*'|[^'"<>])*)>([^<]*)/g)) {
    line += bare.slice(counted, index).split('\n').length - 1
    counted = index
    if (!isIt(name)) continue
    const written = !given ? [] : [...inside.matchAll(/(?:^|\s)([a-z][\w-]*)=(?:"([^"]*)"|'([^']*)')/g)].map(([, key, a, b]) => [key, a ?? b])
    const signs = written.flatMap(([key, value]) => (key === 'class' ? classes(value).map((one) => classes(given.class).includes(one)) : key in given ? [given[key] === value] : []))
    const parts = after.split(/{{(?:(?!{{|}})[\s\S])*}}/).map(flat).filter(Boolean)
    signs.push(...parts.map((part) => flat(words).includes(part)))
    if (signs.includes(false)) continue
    // A class that is written nowhere here may be bound, or come from outside. One that is written says more.
    found.push({ line, score: signs.length })
  }
  const most = found.reduce((most, { score }) => Math.max(most, score), 0)
  const best = found.filter(({ score }) => score === most)
  return best.length === 1 ? best[0].line : 0
}

/** The name of a file as somebody in this folder would write it, or '' if it does not look like one. */
export function fileName(file, { folder = '', built = '' } = {}) {
  let name = file
  if (/^https?:/.test(built) && !/^([a-z][\w+.-]*:|\/)/i.test(file)) name = new URL(encodeURI(file), built).pathname
  try {
    name = decodeURI(name)
  } catch {
    // A name can have a percent sign of its own.
  }
  name = name.replace(/\\/g, '/').replace(/^(webpack|turbopack|webpack-internal|file):\/\/+/, '').replace(/^.*?\[project\]\//, '').replace(/^\/@fs\//, '').replace(/^\/?(?=[a-z]:\/)/i, '').replace(/[?#].*$/, '')
  const home = `${folder.replace(/\\/g, '/').replace(/\/$/, '')}/`
  if (home.length > 1 && name.toLowerCase().startsWith(home.toLowerCase())) name = name.slice(home.length)
  else if (!/^[a-z]:\//i.test(name)) name = name.replace(/^(\.?\/)+/, '')
  return /^[\p{L}\p{N}_@.:/ ()[\]+,$~-]{1,260}$/u.test(name) && /\.\w+$/.test(name) ? name : ''
}

/** What stands in that line of the code. */
export const codeAt = (text, line) => flat(text.split('\n')[line - 1] ?? '')
