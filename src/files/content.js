// Reads files of a folder for the screen. The shapes are in src-tauri/wire/src/files.rs.
import { ask } from '../engine.js'
import { keyOf } from '../layout/same.js'

const MOST = 24
/** { stamp, content }, the ones used last at the end. */
const kept = new Map()

/** Changes when the file does. `about` comes from `known` or `list` of the engine. */
export const stampOf = ({ size, changed }) => `${size}-${changed}`

/** What is in a file: {path, size, changed, what}. With the `stamp` of last time, it is not read again. */
export function contentOf(folder, path, stamp = '') {
  const key = keyOf(folder, path)
  const old = kept.get(key)
  kept.delete(key)
  const content = stamp && old?.stamp === stamp ? old.content : ask('files', 'read', { folder, path })
  kept.set(key, { stamp, content })
  if (kept.size > MOST) kept.delete(kept.keys().next().value)
  // A failure is no answer to keep.
  content.catch(() => kept.get(key)?.content === content && kept.delete(key))
  return content
}

export const isSvg = (path) => /\.svg$/i.test(path)

/** An address for <img>. In there an SVG runs no scripts and loads nothing. */
export const svgUrl = (text) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`

/** The same for what `contentOf` gave, or '' if it is no picture. */
export function pictureUrl({ path, what }) {
  if (what.picture) return `data:${what.picture.kind};base64,${what.picture.base64}`
  return what.text && !what.text.cut && isSvg(path) ? svgUrl(what.text.text) : ''
}
