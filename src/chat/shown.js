// What of a reply is more than text: paths, pictures, drawings and commands. Nothing here knows the screen.

/** A path that long is none. */
const LONGEST = 400
/** Bytes of a picture that stands in the text itself. */
const LARGEST = 2 << 20

const decoded = (text) => {
  try {
    return decodeURI(text)
  } catch {
    // Not everything with a % in it is encoded.
    return text
  }
}

/** `src/a.js:12` as {path, line}, or null if it cannot be the path of a file. Only the engine knows whether there is one. */
export function pathIn(text) {
  if (text.length > LONGEST) return null
  const whole = /^file:\/\/\//i.test(text) ? decoded(text.slice(8)) : text.trim()
  const [, path = '', line, mark] = /^(.*?)(?::(\d+)(?:[:-]\d+)?|#L(\d+)(?:-L?\d+)?)?$/.exec(whole) ?? []
  // Two slashes at the start lead to another computer.
  if (/[<>"|?*\p{Cc}]|^[\\/]{2}/u.test(path) || path.replace(/^[a-z]:(?=[\\/])/i, '').includes(':')) return null
  if (!/[./\\]/.test(path) && !/^([A-Z][a-z]+file|[A-Z]{4,})$/.test(path)) return null
  return { path, line: Number(line ?? mark ?? 0) }
}

/** The same for the address of a link. */
export const pathOf = (href) => pathIn(/^file:/i.test(href) ? href : decoded(href))

/** Where a picture comes from: {path}, {web}, {data} or {problem}. Null for an address that leads to none. */
export function pictureIn(href) {
  const web = href.startsWith('//') ? `https:${href}` : href
  if (/^https?:/i.test(web)) return URL.canParse(web) ? { web: new URL(web).href } : null
  if (/^data:/i.test(href)) {
    if (!/^data:image\/(png|jpeg|gif|webp|avif|bmp|x-icon|svg\+xml)[;,]\S*$/i.test(href)) return null
    return href.length * 0.75 > LARGEST ? { problem: 'pictureLarge' } : { data: href }
  }
  const path = pathOf(href)?.path
  return path ? { path } : null
}

/** The text of an SVG that stands in an address, or ''. Fails if the address is broken. */
export function svgIn(data) {
  const [, base64, body] = /^data:image\/svg\+xml(?:;(?!base64)[^;,]*)*(;base64)?,(.*)$/i.exec(data) ?? []
  if (!body) return ''
  return base64 ? new TextDecoder().decode(Uint8Array.from(atob(body), (letter) => letter.charCodeAt(0))) : decodeURIComponent(body)
}

/** One <svg> and nothing else but what may stand before it. */
const SVG = /^\s*(?:<\?xml[^>]*\?>\s*|<!--(?:(?!-->)[^])*-->\s*|<!doctype\s+svg[^>]*>\s*)*<svg[\s>][^]*<\/svg>\s*$/i

/** What a block of code can be drawn as: "svg", "mermaid", "html" or ''. */
export function drawnAs(language, text) {
  const name = language.toLowerCase()
  if (name === 'svg' || (['xml', 'html', ''].includes(name) && SVG.test(text))) return 'svg'
  return ['mermaid', 'html'].includes(name) ? name : ''
}

/** Whether HTML was written to be looked at. Otherwise it is a piece of code. */
export const isPage = (html) => /<!doctype|<html|<style/i.test(html)

const SHELLS = ['powershell', 'pwsh', 'ps1', 'cmd', 'bat', 'bash', 'sh', 'shell', 'console']
export const isShell = (language) => SHELLS.includes(language.toLowerCase())

/** What a shell prints before a command. */
const PROMPT = /^(?:\$ |PS(?: [^>\n]*)?> ?|[a-z]:\\[^>\n]*>)/i

/** The commands in a block. If some lines have a prompt, the others are what the commands printed. */
export function commandsIn(text) {
  const lines = text.trimEnd().split('\n')
  if (!lines.some((line) => PROMPT.test(line))) return lines.join('\n')
  const typed = []
  /** The sign with which this shell goes on in the next line, and the word that ends a <<text. */
  let sign = ''
  let word = ''
  let goesOn = false
  lines.forEach((line, n) => {
    if (word) {
      typed.push(line)
      if (line.trim() === word) word = ''
      return
    }
    if (!goesOn && !PROMPT.test(line)) return
    if (!goesOn) sign = line[0] === '$' ? '\\' : /^PS/i.test(line) ? '`' : '^'
    const own = goesOn ? line.replace(/^>>? /, '') : line.replace(PROMPT, '')
    typed.push(own)
    goesOn = own.endsWith(sign)
    const end = sign === '\\' && /(?<!<)<<-?\s*(['"]?)(\w+)\1/.exec(own)?.[2]
    if (end && lines.slice(n + 1).some((later) => later.trim() === end)) word = end
  })
  return typed.join('\n')
}

/** Width and height that fit into a box, with the same shape. A small picture stays small. */
export function fit(width, height, most, high) {
  const part = Math.min(1, most / width, high / height)
  return { width: Math.max(1, Math.round(width * part)), height: Math.max(1, Math.round(height * part)) }
}
