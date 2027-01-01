// Where a project can go in the list. Only rules, so that they can be tested without a screen. `rows` are those of layout/chats.js.

/** The projects among which this one can go, the pinned ones or the others: [{ folder, from, to }]. Its rows go `from` its name `to` the next one. */
function groupOf(rows, folder) {
  const heads = rows.flatMap((row, n) => (row.kind === 'folder' ? [{ folder: row.folder, pinned: row.pinned, from: n }] : []))
  heads.forEach((head, n) => (head.to = heads[n + 1]?.from ?? rows.length))
  const own = heads.find((head) => head.folder === folder)
  return own ? heads.filter(({ pinned }) => pinned === own.pinned) : []
}

/** The place nearest to `y`, which counts in rows: { before, row }. `before` is the project after it, or '' at the end. Null leaves it where it is. */
export function gapAt(rows, folder, y) {
  const group = groupOf(rows, folder)
  const own = group.findIndex((head) => head.folder === folder)
  const found = group.findIndex(({ from, to }) => y < (from + to) / 2)
  const n = found < 0 ? group.length : found
  if (own < 0 || n === own || n === own + 1) return null
  return { before: group[n]?.folder ?? '', row: group[n]?.from ?? group.at(-1).to }
}

/** The folders of its group once it stands before another one. Without that one, nothing changes. */
export function orderWith(rows, folder, before) {
  const all = groupOf(rows, folder).map((head) => head.folder)
  if (before && !all.includes(before)) return all
  const others = all.filter((other) => other !== folder)
  if (all.length) others.splice(before ? others.indexOf(before) : others.length, 0, folder)
  return others
}

/** The same after one step up (-1) or down (1). Empty if there is no room. */
export function stepped(rows, folder, by) {
  const all = groupOf(rows, folder).map((head) => head.folder)
  const [from, to] = [all.indexOf(folder), all.indexOf(folder) + by]
  if (from < 0 || !(to in all)) return []
  ;[all[from], all[to]] = [all[to], all[from]]
  return all
}
