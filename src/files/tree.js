// The rows of the tree, made from what the engine says about the folders. Nothing here knows the screen.
import { placeFor } from '../ui/menu-keys.js'

export const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1)
export const folderOf = (path) => path.slice(0, Math.max(0, path.lastIndexOf('/')))
const join = (folder, name) => (folder ? `${folder}/${name}` : name)

/** The path on this computer, for other programs. */
export function fullPath(folder, path) {
  const sign = folder.includes('\\') ? '\\' : '/'
  return [folder.replace(/[\\/]+$/, ''), ...path.split('/').filter(Boolean)].join(sign)
}

/** The folders that a file is in, the outermost first. */
export function above(path) {
  const parts = path.split('/').slice(0, -1)
  return parts.map((_, n) => parts.slice(0, n + 1).join('/'))
}

/** The folders to ask the engine for: open ones that are not in a closed one, and the folder itself. */
export const toAsk = (open) => ['', ...open.filter((path) => above(path).every((one) => open.includes(one)))]

/**
 * One row for each thing that can be seen: {path, name, level, folder, open, ignored, mark, dot, gone, place, of}.
 * `listings` are those of files.rs by their path, `open` the paths of the open folders, and `marks` what git says.
 * `dot`: something in this folder changed. `gone`: git knows this file, but it is not there any more.
 * A row with a `note` stands in an open folder instead of files: "loading", "empty", "more", or "why" with the reason.
 */
export function rowsOf({ listings, open, marks = {} }) {
  const opened = new Set(open)
  const dots = new Set()
  const removed = {}
  for (const [path, mark] of Object.entries(marks)) {
    above(path).forEach((one) => dots.add(one))
    if (mark === 'removed') (removed[folderOf(path)] ??= []).push(nameOf(path))
  }

  const rows = []
  function add(folder, level, ignored, isNew) {
    const listing = listings[folder]
    const note = (note, why) => rows.push({ path: `${folder}/?${note}`, note, why, level })
    if (!listing) return note('loading')
    if (listing.why) return note('why', listing.why)
    const entries = [...listing.entries]
    for (const name of removed[folder] ?? []) {
      if (entries.some((entry) => entry.name === name)) continue
      const next = entries.findIndex((entry) => !entry.folder && entry.name.toLowerCase() > name.toLowerCase())
      entries.splice(next < 0 ? entries.length : next, 0, { name, gone: true })
    }
    entries.forEach((entry, n) => {
      const path = join(folder, entry.name)
      const row = {
        path,
        name: entry.name,
        level,
        folder: Boolean(entry.folder),
        open: Boolean(entry.folder) && opened.has(path),
        ignored: ignored || Boolean(entry.ignored),
        mark: marks[path] ?? (isNew ? 'new' : ''),
        dot: dots.has(path),
        gone: Boolean(entry.gone),
        place: n + 1,
        of: entries.length,
      }
      rows.push(row)
      if (row.open) add(path, level + 1, row.ignored, row.mark === 'new')
    })
    if (!entries.length) note('empty')
    if (listing.more) note('more')
  }
  add('', 1, false, false)
  return rows
}

/** What a key does in the tree: {go: number of a row}, {fold: path of a folder} to open or close it, or null. */
export function moveTo(rows, now, key, page = 10) {
  const row = rows[now]
  const inside = (n) => ({ go: Math.min(Math.max(n, 0), rows.length - 1) })
  const steps = { ArrowDown: now + 1, ArrowUp: now - 1, PageDown: now + page, PageUp: now - page, Home: 0, End: rows.length }
  if (!rows.length) return null
  if (key in steps) return inside(steps[key])
  if (key === 'ArrowRight') {
    if (!row?.folder) return null
    return row.open ? inside(now + 1) : { fold: row.path }
  }
  if (key === 'ArrowLeft') {
    if (row?.open) return { fold: row.path }
    const parent = rows.findLastIndex((other, n) => n < now && other.level < row?.level)
    return parent < 0 ? null : { go: parent }
  }
  const found = placeFor(key, now, rows.map(({ name }) => name ?? ''))
  return found < 0 ? null : { go: found }
}
