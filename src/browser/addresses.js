// Web addresses as people type them, and which of them stay on this computer.

const parse = (text) => {
  try {
    return new URL(text)
  } catch {
    return null
  }
}

export const hostOf = (url) => parse(url)?.host ?? ''

/** True if the address always means this computer. src-tauri/src/browser/rules.rs decides what may load; this is for the screen. */
export function isHere(url) {
  const host = (parse(url)?.hostname ?? '').replace(/\.$/, '')
  // The last one is 127.x.x.x, written as an address of the newer kind.
  return host === 'localhost' || host.endsWith('.localhost') || host === '[::1]' || /^127\.\d+\.\d+\.\d+$/.test(host) || /^\[::ffff:7f..:/.test(host)
}

export const isWeb = (url) => /^https?:/i.test(url)

/** Why nothing came from an address. `status` is a number as in `Event::At` of src-tauri/src/browser.rs. */
export function whyNot(status) {
  if (status >= 1 && status <= 5) return 'unsafe'
  if (status >= 8 && status <= 11) return 'broken'
  return { 7: 'slow', 12: 'refused', 13: 'nowhere', 14: 'stopped' }[status] ?? 'nothing'
}

/** Where an action of the model happens, for the rules: the host, or '' for this computer. */
export const siteOf = (url) => (isHere(url) ? '' : (parse(url)?.hostname || url))

/** Whether a yes to `site` is also one for `host`, as `may_open` in browser/rules.rs sees it. */
export function covers(site, host) {
  const base = site.replace(/^www\./, '')
  return host === base || host.endsWith(`.${base}`)
}

/** Whether `url` only leads to another part of the page at `open`: "…/a#b" from "…/a". */
export function isPartOf(url, open) {
  const [page, part] = url.split('#')
  return part !== undefined && page === open.split('#')[0]
}

/** What a person typed as a full address, or '' if it cannot be one: "3000/a", ":3000", "localhost:5173/a", "example.com". */
export function toAddress(typed) {
  const text = typed.trim()
  if (!text || /\s/.test(text)) return ''
  const [, port, path] = /^:?(\d+)([/?#].*)?$/.exec(text) ?? []
  if (port) return port >= 10 && port < 65536 ? new URL(path ?? '/', `http://localhost:${port}`).href : ''
  // "localhost:3000" also looks like a scheme with a path, so only "//" counts as one.
  const full = /^[a-z][a-z\d+.-]*:\/\//i.test(text) ? text : `http://${text}`
  const url = parse(full)
  if (!url || !/^https?:$/.test(url.protocol) || url.username) return ''
  // Servers print this when they listen everywhere. No browser on Windows can open it.
  if (url.hostname === '0.0.0.0') url.hostname = 'localhost'
  const isNumber = /^[\d.]+$/.test(url.hostname)
  if (!isHere(url.href) && !isNumber && !url.hostname.includes('.')) return ''
  if (full !== text && !isHere(url.href) && !isNumber) url.protocol = 'https:'
  return url.href
}

/** Ports of this computer that a text names, such as the output of a development server. */
export function portsIn(text) {
  const found = text.matchAll(/https?:\/\/(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1?\]):(\d{2,5})\b/g)
  return [...new Set([...found].map((match) => Number(match[1])).filter((port) => port < 65536))]
}
