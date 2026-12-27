// The lines of a text file. Nothing here knows the screen.

/** Counted as the engine does: an empty line at the end is none. */
export function linesOf(text) {
  const lines = text.replaceAll('\r\n', '\n').split('\n')
  if (!lines.at(-1)) lines.pop()
  return lines
}

/** 'src/a.js:12-18' */
export const asRange = (path, first, last) => `${path}:${first}${last > first ? `-${last}` : ''}`

/** What a comment remembers of a line. */
const SHORT = 200
/** `first` and `last` are numbers of lines, from 1. */
export const placeOf = (lines, first, last) => ({ first, last, head: lines[first - 1].slice(0, SHORT), tail: lines[last - 1].slice(0, SHORT) })

/** The number that the first of these lines has now: the nearest place that reads the same, or 0 if there is none. */
export function findLines(lines, { first, last, head, tail }) {
  let best = 0
  lines.forEach((line, n) => {
    const end = lines[n + last - first]
    if (end === undefined || line.slice(0, SHORT) !== head || end.slice(0, SHORT) !== tail) return
    if (!best || Math.abs(n + 1 - first) < Math.abs(best - first)) best = n + 1
  })
  return best
}

/** Where these words are: [{line, from, to}], at most `most`. */
export function findIn(lines, words, most = 10_000) {
  const found = []
  if (!words) return found
  const pattern = new RegExp(words.replace(/[\\^$.*+?()[\]{}|/]/g, '\\$&'), 'giu')
  for (let n = 0; n < lines.length; n++) {
    for (const match of lines[n].matchAll(pattern)) {
      if (found.length === most) return found
      found.push({ line: n + 1, from: match.index, to: match.index + match[0].length })
    }
  }
  return found
}

/**
 * The coloured parts of a line, [text, kind], cut at its marks {from, to, now}. Each part then has a third value: 'hit'
 * inside of a mark, 'now' in the one the person is at, or ''.
 */
export function withMarks(parts, marks) {
  const out = []
  let at = 0
  for (const [text, kind] of parts) {
    const end = at + text.length
    const cuts = marks.flatMap(({ from, to }) => [from, to]).filter((cut) => cut > at && cut < end)
    const edges = [at, ...cuts, end]
    for (let n = 1; n < edges.length; n++) {
      const mark = marks.find(({ from, to }) => from <= edges[n - 1] && to >= edges[n])
      out.push([text.slice(edges[n - 1] - at, edges[n] - at), kind, mark ? (mark.now ? 'now' : 'hit') : ''])
    }
    at = end
  }
  return out
}

/** How many columns a line takes, about. */
function columns(line) {
  let sum = line.length
  for (let n = 0; n < line.length; n++) {
    const code = line.charCodeAt(n)
    if (code === 9) sum += 3
    else if (code >= 0x1100) sum++
  }
  return sum
}

export function widest(lines) {
  let [best, most] = ['', 0]
  for (const line of lines) {
    // A line that is too short for it, even in Korean, need not be counted.
    const count = line.length * 4 > most ? columns(line) : 0
    if (count > most) [best, most] = [line, count]
  }
  return best
}
