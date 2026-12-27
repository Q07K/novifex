// The lines of a change as rows of the screen. The shapes come from src-tauri/wire/src/work.rs.

/**
 * One row for each line: {sign, old, now, text, mark}. `old` and `now` are line numbers; a removed line has the number
 * that the next line of the new file has. `mark` is [from, to], the part of a changed line that is different.
 * A row {gap: true} stands between two hunks.
 */
export function rowsOf({ hunks }) {
  const rows = []
  for (const hunk of hunks) {
    let { old, new: now } = hunk
    if (rows.length || old > 1 || now > 1) rows.push({ gap: true, now })
    const start = rows.length
    for (const { sign, text } of hunk.lines) {
      rows.push({ sign, old, now, text, mark: null })
      if (sign === '-' || sign === ' ') old++
      if (sign === '+' || sign === ' ') now++
    }
    markWords(rows, start)
  }
  return rows
}

/** Where as many lines came as went, each pair is shown with the part that differs. */
function markWords(rows, start) {
  for (const { from, to } of blocksOf(rows, start)) {
    const block = rows.slice(from, to + 1).filter((row) => row.sign !== '\\')
    const gone = block.filter((row) => row.sign === '-')
    const come = block.filter((row) => row.sign === '+')
    if (gone.length !== come.length) continue
    gone.forEach((row, n) => {
      const [a, b] = [row.text, come[n].text]
      const most = Math.min(a.length, b.length)
      let head = 0
      while (head < most && a[head] === b[head]) head++
      let tail = 0
      while (tail < most - head && a.at(-1 - tail) === b.at(-1 - tail)) tail++
      // Lines that share next to nothing are easier to read without marks.
      if (a.slice(0, head).trim().length + a.slice(a.length - tail).trim().length < 3) return
      row.mark = [head, a.length - tail]
      come[n].mark = [head, b.length - tail]
    })
  }
}

const isChange = (row) => row.sign === '-' || row.sign === '+' || row.sign === '\\'

/** Lines that changed together: [{from, to}], both included. */
export function blocksOf(rows, start = 0) {
  const blocks = []
  for (let n = start; n < rows.length; n++) {
    if (!isChange(rows[n])) continue
    if (blocks.at(-1)?.to === n - 1) blocks.at(-1).to = n
    else blocks.push({ from: n, to: n })
  }
  return blocks
}

/** What a comment remembers of its last line, so that it finds it again after the file has changed. */
export const spotOf = ({ sign, old, now, text }) => ({ sign, old, now, text })

/** The row for a spot: the same line, or the nearest one that reads the same. -1 if it is gone. */
export function find(rows, spot) {
  let best = -1
  rows.forEach((row, n) => {
    if (row.sign !== spot.sign || row.text !== spot.text) return
    if (best < 0 || Math.abs(row.now - spot.now) < Math.abs(rows[best].now - spot.now)) best = n
  })
  return best
}

/** The rows as the model reads them, like a patch. */
export const asText = (rows) => rows.filter((row) => !row.gap && row.sign !== '\\').map((row) => row.sign + row.text).join('\n')
