// A page of a project loads its styles, scripts and pictures from the folder. The frame loads nothing, so they are put
// into the page as text. Every file comes through `read`, and the engine gives it only files of the folder.

import { tags } from './source.js'

const FILES = 60
/** Letters of base64 for all of them together. */
const ROOM = 20_000_000
const TYPES = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', avif: 'image/avif', svg: 'image/svg+xml', ico: 'image/x-icon' }

const PICTURE = new RegExp(`\\.(${Object.keys(TYPES).join('|')})$`, 'i')

const decoded = (name) => {
  try {
    return decodeURIComponent(name)
  } catch {
    // Not everything with a % in it is encoded.
    return name
  }
}

/** 'css/a.css' as written in 'site/index.html' → 'site/css/a.css'. Null for anything that is not in the folder. */
export function follow(from, link) {
  const names = link.trim().split(/[?#]/)[0].split('/').map(decoded)
  // A name has no slash in it, however it is written.
  if (names.some((name) => name.includes('/'))) return null
  const path = names.join('/')
  if (!path || /^[a-z][a-z\d+.-]*:/i.test(path) || path.startsWith('//') || path.includes('\\')) return null
  const parts = path.startsWith('/') ? [] : from.split('/').slice(0, -1)
  for (const part of path.split('/')) {
    if (part === '..') {
      if (!parts.length) return null
      parts.pop()
    } else if (part && part !== '.') parts.push(part)
  }
  return parts.join('/') || null
}

/** What the preview shows. */
export const PAGE = /\.(html?|svg)$/i

/** The page of the folder that a link leads to: {path, id}, or null. For a folder it is the index.html in it. */
export function pageOf(from, link) {
  const [, way, id] = /^([^?#]*)[^#]*#?(.*)$/s.exec(link.trim())
  const path = follow(from, /(^|\/)\.{0,2}$/.test(way) && way ? way.replace(/\/?$/, '/index.html') : way)
  return path && PAGE.test(path) ? { path, id } : null
}

export function toText(base64) {
  return new TextDecoder().decode(Uint8Array.from(atob(base64), (sign) => sign.charCodeAt(0)))
}

const attribute = (tag, name) => {
  const found = new RegExp(`\\s${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, 'i').exec(tag)
  return (found?.[1] ?? found?.[2] ?? found?.[3])?.replaceAll('&amp;', '&')
}

async function replace(text, pattern, make) {
  const parts = await Promise.all([...text.matchAll(pattern)].map(async (match) => ({ match, now: await make(...match) })))
  let out = ''
  let from = 0
  for (const { match, now } of parts) {
    out += text.slice(from, match.index) + (now ?? match[0])
    from = match.index + match[0].length
  }
  return out + text.slice(from)
}

/** `read(path)` gives base64. Resolves with {page, missing}: `missing` are the paths that could not be put in. */
export async function bring(page, path, read) {
  const missing = new Set()
  const known = new Map()
  let room = ROOM
  const load = async (file) => {
    const base64 = known.size < FILES ? await read(file).catch(() => null) : null
    room -= base64?.length ?? 0
    return room < 0 ? null : base64
  }
  // Scripts of the page can read what is put into it. So a page gets only files of the right kind, and never one that a
  // person keeps to themselves, such as `<link rel="stylesheet" href=".env">`.
  const get = (from, link, kind) => {
    const file = follow(from, link)
    if (!file || !kind.test(file)) return Promise.resolve(void (/^data:|^blob:|^#|^about:|^\s*$/i.test(link) || missing.add(link)))
    if (!known.has(file)) known.set(file, load(file))
    return known.get(file).then((base64) => (base64 === null ? void missing.add(file) : { file, base64 }))
  }
  const picture = async (from, link) => {
    const found = await get(from, link, PICTURE)
    const type = found && TYPES[found.file.split('.').at(-1).toLowerCase()]
    return type && `data:${type};base64,${found.base64}`
  }
  const styles = async (text, from, deep = 0) => {
    const whole = await replace(text, /@import\s+(?:url\(\s*)?["']?([^"')\s;]+)["']?\s*\)?([^;{}]{0,200});/g, async (_, link, media) => {
      const found = deep < 5 && (await get(from, link, /\.css$/i))
      const inner = found && (await styles(toText(found.base64), found.file, deep + 1))
      return found ? (media.trim() ? `@media ${media.trim()} {${inner}}` : inner) : ''
    })
    return replace(whole, /url\(\s*(?:"([^"]*)"|'([^']*)'|([^"'()\s]+))\s*\)/g, async (_, a, b, c) => {
      const data = await picture(from, a ?? b ?? c)
      return data && `url("${data}")`
    })
  }

  // What stands in the place of an element, or nothing if it stays as it is.
  const put = {
    async link(tag) {
      const link = attribute(tag.text, 'href')
      const found = link && /stylesheet/i.test(attribute(tag.text, 'rel') ?? '') && (await get(path, link, /\.css$/i))
      if (!found) return null
      const media = attribute(tag.text, 'media')
      const text = (await styles(toText(found.base64), found.file)).replace(/<\/style/gi, '<\\/style')
      return `<style${media ? ` media="${media.replaceAll('"', '')}"` : ''}>${text}</style>`
    },
    async style(tag, inside) {
      return tag.text + (await styles(inside, path))
    },
    async script(tag, inside) {
      const link = attribute(tag.text, 'src')
      const found = link && (await get(path, link, /\.m?js$/i))
      if (!found) return null
      const module = attribute(tag.text, 'type') === 'module'
      const text = toText(found.base64).replace(/<\/script/gi, '<\\/script')
      // A module with imports would only fail without a word.
      if (module && /^\s*import\b/m.test(text)) return void missing.add(found.file)
      // These wait until the page is there, and a script in the text does not.
      if (!module && /\sdefer\b/i.test(tag.text)) return { later: `<script>${text}</` + 'script>' }
      return `<script${module ? ' type="module"' : ''}>${text}`
    },
    async img(tag) {
      const name = attribute(tag.text, 'src') ? 'src' : 'href'
      const link = attribute(tag.text, name)
      const data = link && (await picture(path, link))
      return data && tag.text.replace(new RegExp(`(\\s${name}\\s*=\\s*)(?:"[^"]*"|'[^']*'|[^\\s>]+)`, 'i'), (_, start) => `${start}"${data}"`)
    },
  }
  put.image = put.source = put.input = put.img
  const all = tags(page)
  const parts = await Promise.all(
    all.map(async (tag, n) => {
      if (tag.closes || !Object.hasOwn(put, tag.name)) return null
      const raw = tag.name === 'style' || tag.name === 'script'
      const end = raw ? (all[n + 1]?.start ?? page.length) : tag.end
      const text = await put[tag.name]({ ...tag, text: page.slice(tag.start, tag.end) }, page.slice(tag.end, end))
      return text && { start: tag.start, end, text }
    }),
  )
  let out = ''
  let from = 0
  let later = ''
  for (const { start, end, text } of parts.filter(Boolean)) {
    out += page.slice(from, start) + (text.later ? '<script>' : text)
    later += text.later ?? ''
    from = end
  }
  return { page: out + page.slice(from) + later, missing: [...missing] }
}
