// Markdown to Vue nodes. The text comes from a model, so nothing of it may become HTML: only the node types below exist.
import { Marked } from 'marked'
import { h } from 'vue'
import { colourIn, partsWithColours } from './colours.js'
import { pathIn, pathOf, pictureIn } from './shown.js'

/** Models forget the <…> that Markdown wants around a path with a space in it. */
const spaced = {
  name: 'spaced',
  level: 'inline',
  start: (text) => /!?\[/.exec(text)?.index,
  tokenizer(text) {
    const [raw, mark, name, href] = /^(!?)\[([^[\]\n]*)\]\(([^()<>"'\n]* [^()<>"'\n]*\.\w{1,5})\)/.exec(text) ?? []
    if (raw) return { type: mark ? 'image' : 'link', raw, text: name, href, tokens: this.lexer.inlineTokens(name) }
  },
}
const reader = new Marked({ extensions: [spaced] })

/**
 * Splits a text into blocks. `before` is the last result: while a text grows, its finished blocks stay the same objects,
 * and only the last one is read again.
 */
export function toBlocks(text, before = { text: '', blocks: [] }) {
  text = text.replace(/\r\n?/g, '\n')
  let done = []
  if (before.text && text.startsWith(before.text)) {
    if (text.length === before.text.length) return before
    // An empty line does not end a list, so the block before it is not finished either.
    done = before.blocks.slice(0, Math.max(0, before.blocks.findLastIndex((block) => block.type !== 'space')))
  }
  const start = done.reduce((sum, block) => sum + block.raw.length, 0)
  return { text, blocks: [...done, ...reader.lexer(text.slice(start))] }
}

const NAMES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0' }

/** The lexer leaves "&amp;" and the like for the browser. */
export function plain(text) {
  return text.replace(/&(?:#(\d{1,7})|#x([\da-f]{1,6})|([a-z]+));/gi, (all, number, hex, name) => {
    if (name) return Object.hasOwn(NAMES, name) ? NAMES[name] : all
    const code = number ? Number(number) : parseInt(hex, 16)
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : all
  })
}

/** The address if it leads to a web page, or ''. */
export function webAddress(href) {
  const url = URL.canParse(href) ? new URL(href) : null
  return url && ['http:', 'https:'].includes(url.protocol) ? url.href : ''
}

/** The paths of the pictures that a text shows. */
export function picturesIn(text) {
  const found = []
  if (text.includes('![')) reader.walkTokens(reader.lexer(text), ({ type, href }) => type === 'image' && found.push(pictureIn(plain(href))?.path))
  return found.filter(Boolean)
}

function picture(token, parts) {
  const [name, from] = [plain(token.text), pictureIn(plain(token.href))]
  return from ? h(parts.picture, { from, name }) : h('span', { title: token.href }, name || token.href)
}

function link(token, parts) {
  const href = plain(token.href)
  const to = webAddress(href)
  // Only a line is a place in a file that we can go to.
  const path = to ? null : pathOf(href.replace(/#(?!L\d).*$/, ''))
  const [first, more] = token.tokens
  // An address may break after a hyphen, where words do not.
  const look = first?.type === 'text' && /^[!-~]*\/[!-~]*$/.test(token.text) ? { class: 'address' } : {}
  const way = (children) => (to ? h(parts.link, { to, ...look }, children) : path ? h(parts.path, { ...path, ...look }, children) : h('span', { title: token.href }, children()))
  const shown = first?.type === 'image' && !more && pictureIn(plain(first.href))?.path
  if (!shown) return way(() => inline(token.tokens, parts, true))
  // A click on the picture shows it large, so a way to anything else stands beside it.
  const bare = (one) => one.replace(/^\.\//, '')
  return [picture(first, parts), ...(to || (path && bare(path.path) !== bare(shown)) ? [' ', way(() => [to ? new URL(to).host : path.path])] : [])]
}

const withColours = (text, parts) => partsWithColours(text).map((part, n) => (n % 2 ? h(parts.colour, { text: part }) : part)).filter(Boolean)

function code({ text }, parts) {
  if (colourIn(text)) return h(parts.colour, { text, code: true })
  const shown = () => h('code', withColours(text, parts))
  const path = pathIn(text)
  return path ? h(parts.path, path, shown) : shown()
}

/** Nothing in a link can be pressed but the link. */
function inline(tokens, parts, inLink = false) {
  return tokens.flatMap((token) => {
    switch (token.type) {
      case 'text':
        if (token.tokens) return inline(token.tokens, parts, inLink)
        return inLink ? plain(token.text) : withColours(plain(token.text), parts)
      case 'escape':
        return token.text
      case 'strong':
      case 'em':
      case 'del':
        return h(token.type, inline(token.tokens, parts, inLink))
      case 'codespan':
        return inLink ? h('code', token.text) : code(token, parts)
      case 'br':
        return h('br')
      case 'checkbox':
        return h('input', { type: 'checkbox', disabled: true, checked: token.checked })
      case 'link':
        return link(token, parts)
      case 'image':
        return inLink ? plain(token.text) || token.href : picture(token, parts)
      default:
        return /^<br\s*\/?>$/i.test(token.raw) ? h('br') : token.raw
    }
  })
}

/** Whether the end of a block of code is still to come. */
function isOpen(raw) {
  const [, fence] = /^ {0,3}(`{3,}|~{3,})/.exec(raw) ?? []
  return Boolean(fence) && !RegExp(`\\n {0,3}${fence}[${fence[0]}]* *\\n*$`).test(raw)
}

/** One block as nodes. `parts` are the components for { code, link, path, picture, colour }. */
export function toNodes(token, parts) {
  const all = (tokens) => tokens.flatMap((inner) => toNodes(inner, parts))
  switch (token.type) {
    case 'space':
    case 'def':
      return []
    case 'heading':
      return [h(`h${Math.min(token.depth + 2, 6)}`, { class: `depth-${token.depth}` }, inline(token.tokens, parts))]
    case 'paragraph':
      return [h('p', inline(token.tokens, parts))]
    case 'code':
      return [h(parts.code, { text: token.text, language: token.lang?.split(/\s/)[0] ?? '', open: isOpen(token.raw) })]
    case 'blockquote':
      return [h('blockquote', all(token.tokens))]
    case 'list': {
      const items = token.items.map((item) => h('li', { class: { task: item.task } }, all(item.tokens)))
      return [token.ordered ? h('ol', { start: token.start }, items) : h('ul', items)]
    }
    case 'table': {
      const row = (cells, tag) => h('tr', cells.map((cell) => h(tag, { class: cell.align }, inline(cell.tokens, parts))))
      return [h('div', { class: 'table', tabindex: 0 }, h('table', [h('thead', row(token.header, 'th')), h('tbody', token.rows.map((cells) => row(cells, 'td')))]))]
    }
    case 'hr':
      return [h('hr')]
    case 'html':
      return [h('p', { class: 'raw' }, token.raw.trimEnd())]
    default:
      return inline([token], parts)
  }
}
