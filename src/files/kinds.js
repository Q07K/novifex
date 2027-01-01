// How the files of a folder are shown.
import { tags } from '../design/source.js'

const DRAWN = { svg: /\.svg$/i, markdown: /\.(md|markdown)$/i, html: /\.html?$/i }

/** "picture", "media", "svg", "markdown", "html", "text", "design" for a file of the canvas, or "other". */
export function kindOf({ path, what }) {
  if (what.picture) return 'picture'
  if (what.media) return 'media'
  if (!what.text) return /\.fig$/i.test(path) ? 'design' : 'other'
  // Half a drawing or half a page shows nothing, or something wrong.
  if (what.text.cut) return 'text'
  return Object.keys(DRAWN).find((kind) => DRAWN[kind].test(path)) ?? 'text'
}

/** The size that an SVG gives itself, in pixels, or null. The browser would make one up. */
export function sizeOfSvg(text) {
  const tag = tags(text).find(({ name }) => name === 'svg')
  if (!tag) return null
  const value = (name) => new RegExp(`\\s${name}\\s*=\\s*["']([^"']*)["']`, 'i').exec(text.slice(tag.start, tag.end))?.[1] ?? ''
  const pixels = (name) => (/^\s*[\d.]+(px)?\s*$/.test(value(name)) ? parseFloat(value(name)) : 0)
  const box = value('viewBox').trim().split(/[\s,]+/).map(Number)
  const [width, height] = pixels('width') && pixels('height') ? [pixels('width'), pixels('height')] : [box[2], box[3]]
  return width > 0 && height > 0 ? { width: Math.round(width), height: Math.round(height) } : null
}

/** 1536 → "1.5 KB" */
export function sizeText(bytes) {
  let n = 0
  while (bytes >= 1024 && n < 3) [bytes, n] = [bytes / 1024, n + 1]
  return `${bytes < 10 && n ? Number(bytes.toFixed(1)) : Math.round(bytes)} ${['B', 'KB', 'MB', 'GB'][n]}`
}

/** 75 → "1:15", 3675 → "1:01:15" */
export function timeText(seconds) {
  const two = (n) => String(n).padStart(2, '0')
  const [all, hours] = [Math.floor(seconds), Math.floor(seconds / 3600)]
  const minutes = Math.floor(all / 60) % 60
  return `${hours ? `${hours}:${two(minutes)}` : minutes}:${two(all % 60)}`
}
