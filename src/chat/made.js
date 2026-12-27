// What the chat made, turn by turn. Nothing here knows the screen.
import { picturesIn } from './markdown.js'
import { valuesOf } from './rows.js'

const KINDS = { picture: /\.(png|jpe?g|gif|webp|avif|bmp|ico|svg)$/i, page: /\.html?$/i, design: /\.fig$/i, text: /\.(md|markdown)$/i }

/** What a file is to look at: "picture", "page", "design", "text", or '' if it is no result by itself. */
export const kindOf = (path) => Object.keys(KINDS).find((kind) => KINDS[kind].test(path)) ?? ''

/**
 * What commands changed, by chat and line of the turn: `all` are the paths since the chat began, `own` those of the turn.
 * It is only found while the turn is the newest one.
 */
export const byCommands = new Map()

/**
 * Which of the files that commands changed belong to a turn. `before` are the paths at the end of the turn before, if anybody
 * looked then: a file that was copied has an old time. `own` are those that were found for this turn before: the person may have
 * changed them since.
 */
export const ofTurn = (files, turn, before, own = []) => files.filter(({ path, changed }) => (changed >= turn.at && changed <= turn.until) || !turn.before || (before && !before.includes(path)) || own.includes(path))

/** What is read out of a reply, by its item. The same ones are asked for again with everything that happens. */
const read = new WeakMap()
function about(item) {
  if (!read.has(item)) {
    const { text, calls } = item.what.replied
    read.set(item, {
      pictures: picturesIn(text),
      calls: calls.filter(({ tool }) => ['write', 'edit'].includes(tool) || tool.startsWith('canvas_')).map((call) => ({ id: call.id, tool: call.tool, path: valuesOf(call).path })),
    })
  }
  return read.get(item)
}

/**
 * The turns that are over, as rows: { key, kind: "made", line, at, end, until, before, files, pictures, last, from }. `line` and `at` are those of the message that
 * began it, `end` and `until` those of its last line, `before` is the line of the turn before or 0, `files` are the paths that tools wrote, and `pictures` those that its replies show.
 */
export function turnsIn(items, working) {
  const turns = []
  const calls = new Map()
  let turn = null
  let isOver = true
  /** The design that is open, for calls that name none. */
  let design
  for (const item of items) {
    const { what, line, at } = item
    if (what.said && isOver) turn = null
    if (!turn) turns.push((turn = { key: `made-${line}`, kind: 'made', line, at, end: line, until: at, before: turns.at(-1)?.line ?? 0, files: [], pictures: [], last: false, from: [] }))
    if (what.said || what === 'continued') isOver = false
    if (what.replied) {
      const { pictures, calls: made } = about(item)
      turn.pictures.push(...pictures)
      made.forEach((call) => calls.set(call.id, call))
      isOver = !what.replied.calls.length
    }
    if (what.cut || what.failed) isOver = true
    const { tool = '', path } = (what.answered?.ok && calls.get(what.answered.call)) || {}
    if (tool.startsWith('canvas_')) design = path ?? design
    const file = tool === 'canvas_change' ? design : /^canvas_/.test(tool) ? '' : path
    if (typeof file === 'string' && file && !turn.files.includes(file)) turn.files.push(file)
    Object.assign(turn, { end: line, until: at })
  }
  if (turn && !working) turn.last = true
  else turns.pop()
  return turns
}

/** The rows with those of the turns, each below its last reply. */
export function withMade(rows, turns) {
  const all = []
  let n = turns.length
  for (const row of rows.toReversed()) {
    while (n && row.from.at(-1)?.line <= turns[n - 1].end) all.push(turns[--n])
    all.push(row)
  }
  return all.reverse()
}
