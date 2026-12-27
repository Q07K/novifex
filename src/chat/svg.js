// Makes an SVG of a model ready for <img>, or says why it cannot be drawn. In an <img> it runs nothing and loads nothing.

/** Elements, each counted as often as it is drawn. A few lines that repeat themselves can keep the whole app busy forever. */
const MOST = 50_000

const attributesOf = (tag) => /^<svg((?:\s+[^\s=>]+(?:\s*=\s*(?:"[^"]*"|'[^']*'))?)*)/i.exec(tag)?.[1] ?? ''

/** With what a page forgives and a picture does not: names that nobody explained, and the one sign that only HTML knows. */
function whole(text) {
  const start = text.search(/<svg[\s/>]/)
  if (start < 0) return text
  const own = attributesOf(text.slice(start))
  const missing = [
    !/\sxmlns\s*=/.test(own) && ' xmlns="http://www.w3.org/2000/svg"',
    /\sxlink:/.test(text) && !/\sxmlns:xlink\s*=/.test(text) && ' xmlns:xlink="http://www.w3.org/1999/xlink"',
  ]
  const at = start + '<svg'.length
  return (text.slice(0, at) + missing.filter(Boolean).join('') + text.slice(at)).replaceAll('&nbsp;', '&#160;').trimStart()
}

/** Every rule that sets something, also those inside of others. */
const flat = (rules) => [...rules].flatMap((rule) => [...(rule.style ? [rule] : []), ...flat(rule.cssRules ?? [])])

/** Fails for a style that can refer to something in a way that we do not see: by a variable, or with a sign written as its number. */
function clear(css) {
  if (css.includes('\\') || css.includes('--')) {
    for (const one of css.split(';')) if (/^\s*--/.test(one) ? /url|\\/i.test(one) : one.includes('\\') && one.includes('(')) throw new Error('unclear')
  }
  return css
}

/** The same for another attribute, where a "\\" can also be part of a path. */
function clearValue(value) {
  if (value.includes('\\') && /url\(/i.test(value.replace(/\\(?:([\da-f]{1,6})\s?|([^]))/gi, (_, hex, sign) => sign ?? String.fromCodePoint(parseInt(hex, 16))))) throw new Error('unclear')
  return value
}

/** At least as many as the corners of all lines in it. A marker in the middle of a line is drawn at each. */
const cornersIn = (element) => [element, ...element.querySelectorAll('[d], [points]')].reduce((sum, one) => sum + (`${one.getAttribute('d') ?? ''} ${one.getAttribute('points') ?? ''}`.match(/[a-z]|\d+/gi)?.length ?? 0), 1)

/** What each element refers to by a rule of a <style>, as texts. The browser reads the rules, so all of them are written in one way. */
function ruled(root) {
  const all = new Map()
  let found = 0
  for (const { textContent } of root.querySelectorAll('style')) {
    const sheet = new CSSStyleSheet()
    sheet.replaceSync(textContent)
    for (const rule of flat(sheet.cssRules)) {
      const css = clear(rule.style.cssText)
      if (rule instanceof CSSFontFaceRule || !/url\(|data:/i.test(css)) continue
      // A step of an animation, or a rule in another rule: nobody can say here what it is for.
      if (!rule.selectorText || flat([rule]).length > 1 || rule.parentRule?.selectorText) throw new Error('unclear')
      for (const element of root.ownerDocument.querySelectorAll(rule.selectorText)) {
        if (++found > MOST) throw new Error('too many')
        all.set(element, [...(all.get(element) ?? []), css])
      }
    }
  }
  return all
}

/** The ids that a value may mean. As the browser does, without tabs and line ends, and with %61 as "a". */
function idsIn(value) {
  const names = [...value.matchAll(/url\(\s*(?:"([^"]*)"|'([^']*)'|([^)]*))|^\s*(#[^]*)$/gi)].map(([, ...any]) => any.find((one) => one !== undefined).replace(/[\t\n\r]/g, '').trimStart())
  return new Set(names.filter((name) => name[0] === '#').flatMap((name) => [name.slice(1), name.slice(1).trimEnd()]).flatMap((name) => [name, decodeURIComponent(name)]))
}

/** Counts what is drawn for this element, with all that it refers to. */
function isHeavy(root) {
  const known = new Map()
  // Of two with one id, the browser takes the first.
  const ids = new Map([...root.querySelectorAll('[id]')].reverse().map((element) => [element.id, element]))
  let rules
  const weight = (element) => {
    if (known.has(element)) return known.get(element)
    // What refers to itself is not drawn.
    known.set(element, 0)
    let sum = 1
    const values = [...element.attributes].filter(({ name }) => !/^(style|data-.*|aria-.*)$/.test(name)).map(({ name, value }) => (name === 'marker-mid' ? `marker-mid: ${clearValue(value)}` : clearValue(value)))
    for (const value of [...values, clear(element.style?.cssText ?? ''), ...(rules.get(element) ?? [])]) {
      // One in another cannot be counted.
      if (/data:image\/svg/i.test(value.replace(/[\t\n\r]/g, ''))) return Infinity
      const times = /marker(-mid)?:/.test(value) ? cornersIn(element) : 1
      for (const id of idsIn(value)) sum += ids.has(id) ? times * weight(ids.get(id)) : 0
    }
    for (const child of element.children) sum += weight(child)
    known.set(element, sum)
    return sum
  }
  try {
    rules = ruled(root)
    return weight(root) > MOST
  } catch {
    // One thing in another, so deep or so strange that nobody can count it.
    return true
  }
}

/** A length in pixels, or 0 if it depends on what is around it, as "100%" and "2em" do. */
function pixels({ baseVal: { unitType: unit, value } }) {
  return unit === SVGLength.SVG_LENGTHTYPE_NUMBER || unit >= SVGLength.SVG_LENGTHTYPE_PX ? value : 0
}

function sizeOf(root) {
  const { width: w, height: h } = root.viewBox.baseVal ?? { width: 0, height: 0 }
  const [width, height] = ['width', 'height'].map((name) => (root.hasAttribute(name) ? pixels(root[name]) : 0))
  if (width && height) return { width, height }
  if (!w || !h) return { width: width || 300, height: height || 150 }
  if (width || height) return { width: width || (height * w) / h, height: height || (width * h) / w }
  return { width: w, height: h }
}

/** {text, width, height} with a text for `svgUrl`, or {problem} with the name of a text in texts.js. */
export function drawing(svg) {
  const text = whole(svg)
  const page = new DOMParser().parseFromString(text, 'image/svg+xml')
  const wrong = page.querySelector('parsererror')
  const line = Number(/line (\d+)/.exec(wrong?.textContent)?.[1])
  if (wrong && line) return { problem: 'svgLine', line }
  const root = page.documentElement
  if (wrong || !(root instanceof SVGSVGElement)) return { problem: 'svgWrong' }
  if (isHeavy(root)) return { problem: 'svgHeavy' }
  return { text, ...sizeOf(root) }
}
