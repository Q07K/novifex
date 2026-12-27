// Finds paths of files in what a program prints, such as "src/a.js:12:5", "src\a.cs(12,5)" or 'File "C:\work\a.py", line 3'.

/** No path is longer than this. A program can print a line without an end, and the time for it would grow with its square. */
const LONGEST = 1000

/** What may be a path: { path, line, start, end }. Only the disk knows whether there is such a file. */
export function pathsIn(text) {
  const found = []
  const add = (path, start, line, length = path.length) => found.push({ path, line: Number(line ?? 0), start, end: start + length })
  for (const { index, 0: whole, 1: quoted, 2: after } of text.matchAll(/"([^"]+)"(?:, line (\d+))?|[^\s"'`<>|*?]+/g)) {
    if (whole.length > LONGEST) continue
    if (quoted) {
      if (/[./\\]/.test(quoted)) add(quoted, index + 1, after)
      continue
    }
    const start = index + /^[([{,;:=]*/.exec(whole)[0].length
    const word = text.slice(start, index + whole.length).replace(/[.,;:!\]}]+$/, '')
    if (/^[a-z][\w+.-]+:\/\//i.test(word)) continue
    const [all, path, colon, round] = /^((?:[a-z]:)?[^:]+?)(?::(\d+)|\((\d+)(?:,\d+)?\))?(?=:|\)*$)/i.exec(word) ?? []
    if (path && /[./\\]/.test(path) && /[\p{L}\p{N}]/u.test(path)) add(path, start, colon ?? round, all.length)
  }
  return found
}

/** The whole line that row `y` is a part of: its text, and for each letter the cell where it stands, counted from 1. */
export function lineAt(buffer, y) {
  let row = y
  while (row > 0 && buffer.getLine(row)?.isWrapped) row--
  let text = ''
  const cells = []
  do {
    const line = buffer.getLine(row)
    for (let x = 0; x < (line?.length ?? 0); x++) {
      const cell = line.getCell(x)
      // The second half of a wide letter.
      if (!cell.getWidth()) continue
      const letter = cell.getChars() || ' '
      for (let n = 0; n < letter.length; n++) cells.push({ x: x + 1, y: row + 1, width: cell.getWidth() })
      text += letter
    }
    row++
  } while (buffer.getLine(row)?.isWrapped)
  return { text, cells }
}

/** Gives xterm the paths that `known(paths)` finds. `open(event, {path, line})` is for a click, `over(text)` for the mouse. */
export const pathLinks = (buffer, known, open, over) => ({
  async provideLinks(y, done) {
    const { text, cells } = lineAt(buffer(), y - 1)
    const all = pathsIn(text).slice(0, 50)
    const files = all.length ? await known(all.map(({ path }) => path)).catch(() => []) : []
    const links = all.flatMap(({ line, start, end }, n) => {
      const path = files[n]?.path
      if (!path) return []
      const [first, last] = [cells[start], cells[end - 1]]
      return [{
        text: text.slice(start, end),
        range: { start: { x: first.x, y: first.y }, end: { x: last.x + last.width - 1, y: last.y } },
        activate: (event) => open(event, { path, line }),
        hover: () => over(path),
        leave: () => over(''),
      }]
    })
    done(links.length ? links : undefined)
  },
})
