// Finds the tags of a page in its text, so that an element a person points at can be changed where it is written.

const NAME = /<\/?([a-z][^\s/>]*)/iy
/** What is inside of these is text, whatever it looks like. */
const RAW = new Set(['script', 'style', 'textarea', 'title', 'xmp', 'noscript'])
const VOID = new Set(['area', 'base', 'br', 'col', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr'])

/** The place after the sign that ends a tag, or -1. A quote counts only where a value begins. */
function endOf(text, at) {
  const sign = /["'>]/g
  sign.lastIndex = at
  for (let match; (match = sign.exec(text)); ) {
    if (match[0] === '>') return match.index + 1
    let before = match.index - 1
    while (/\s/.test(text[before])) before--
    if (text[before] !== '=') continue
    const end = text.indexOf(match[0], match.index + 1)
    if (end < 0) return -1
    sign.lastIndex = end + 1
  }
  return -1
}

/**
 * Every tag outside of scripts, styles and comments: {name, start, end, closes}. Reads every place once, also in a page
 * that a model never finished: like in a browser, nothing comes after a tag or comment without an end.
 */
export function tags(text) {
  const found = []
  let at = 0
  while (at >= 0 && (at = text.indexOf('<', at)) >= 0) {
    const start = at
    if (text.startsWith('<!--', at)) at = after(text, '-->', at + 2)
    else if (text[at + 1] === '!' || text[at + 1] === '?') at = after(text, '>', at)
    else {
      NAME.lastIndex = at
      const name = NAME.exec(text)?.[1].toLowerCase()
      at = name ? endOf(text, NAME.lastIndex) : at + 1
      if (!name || at < 0) continue
      const closes = text[start + 1] === '/'
      found.push({ name, start, end: at, closes })
      if (closes || !RAW.has(name)) continue
      const end = new RegExp(`</${name}(?=[\\s/>])`, 'gi')
      end.lastIndex = at
      at = end.exec(text)?.index ?? -1
    }
  }
  return found
}

const after = (text, sign, from) => {
  const at = text.indexOf(sign, from)
  return at < 0 ? -1 : at + sign.length
}

/** The page with a number in every opening tag. The number is the place in `opening(text)`. */
export function withMarks(text) {
  let out = ''
  let from = 0
  opening(text).forEach(({ start, name }, n) => {
    const at = start + 1 + name.length
    out += `${text.slice(from, at)} data-nx="${n}"`
    from = at
  })
  return out + text.slice(from)
}

const opening = (text) => tags(text).filter((tag) => !tag.closes)

export const lineOf = (text, mark) => {
  const tag = opening(text)[mark]
  return tag ? text.slice(0, tag.start).split('\n').length : 0
}

/** Where the text of an element without other elements in it is, or null. */
function inner(text, mark) {
  const all = tags(text)
  const tag = opening(text)[mark]
  const next = all[all.findIndex((t) => t.start === tag?.start) + 1]
  const plain = tag && !VOID.has(tag.name) && next?.closes && next.name === tag.name && !text.slice(tag.end, next.start).includes('<')
  return plain ? { start: tag.end, end: next.start } : null
}

const NAMES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' }
const decode = (text) =>
  text.replace(/&(?:#(\d+)|#x([\da-f]+)|(\w+));/gi, (all, ten, hex, name) => {
    const code = ten ? Number(ten) : parseInt(hex, 16)
    return name ? (NAMES[name] ?? all) : code <= 0x10ffff ? String.fromCodePoint(code) : all
  })
const encode = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
const oneLine = (text) => text.replace(/\s+/g, ' ').trim()

/** The words of an element, or null if they cannot be changed safely: other elements inside, or made by a script. */
export function wordsOf(text, mark) {
  const place = inner(text, mark)
  return place && oneLine(decode(text.slice(place.start, place.end)))
}

const STYLE = /\sstyle\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/i

/** Puts new words and styles into one element: change(text, 4, { words: 'Send', styles: { color: '#123456' } }). */
export function change(text, mark, { words, styles = {} }) {
  const tag = opening(text)[mark]
  if (!tag) return text
  let result = text
  const place = words === undefined ? null : inner(text, mark)
  if (place) result = result.slice(0, place.start) + encode(words) + result.slice(place.end)
  const names = Object.keys(styles)
  if (!names.length) return result
  let head = text.slice(tag.start, tag.end)
  const old = head.match(STYLE)
  const kept = decode(old?.[1] ?? old?.[2] ?? old?.[3] ?? '')
    .split(/;(?![^(]*\))/)
    .map((part) => part.trim())
    .filter((part) => part && !names.includes(part.split(':')[0].trim().toLowerCase()))
  // A sign that could end the value would let a colour field write anything into the page.
  const added = names.filter((name) => styles[name]).map((name) => `${name}: ${styles[name].replace(/[;"<>{}]/g, '')}`)
  const style = [...kept, ...added].join('; ').replaceAll('&', '&amp;').replaceAll('"', '&quot;')
  const attribute = style ? ` style="${style}"` : ''
  if (old) head = head.replace(STYLE, () => attribute)
  else head = head.replace(/\s*\/?>$/, (end) => attribute + end)
  return result.slice(0, tag.start) + head + result.slice(tag.end)
}
