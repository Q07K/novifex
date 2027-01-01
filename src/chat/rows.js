// Turns the items of a chat (Item of wire/src/chat.rs) into the rows on the screen.
//
// Rows: { key, kind, ... }
//   said    { line, at, text, pictures }
//   reply   { line, at, text, cut, spent }    cut: "", "person", "length" or "server"
//   work    { parts }                         thinking and tool calls that follow each other
//   note    { what, text, count }             what: "reminded", "cleared", "summed", "hidden", "continued" or "barred"
//   failed  { text, pictures }                pictures: the server refuses those
// Parts of work: { key, kind: "thinking", text } | { key, kind: "call", call, answer, at } | { key, kind: "asked", tool, path, lines }
//
// A reply keeps its key while it is written and after it is finished, so that nothing on the screen is built twice.
// That is why keys count the replies.

function addPart(rows, key, part, item) {
  const last = rows.at(-1)
  if (last?.kind === 'work') {
    last.parts.push(part)
    last.from.push(item)
  } else rows.push({ key, kind: 'work', parts: [part], from: [item] })
}

export const isReply = ({ what }) => Boolean(what.replied || what.cut)

/** `old` are the rows from before. Those that did not change are used again. */
export function toRows(items, old = []) {
  const rows = []
  const calls = new Map()
  let n = 0
  let rules = ''
  for (const item of items) {
    const { line, at, what } = item
    if (typeof what === 'string') rows.push({ key: `note-${line}`, kind: 'note', what, text: '', from: [item] })
    else if (what.said) rows.push({ key: `said-${line}`, kind: 'said', line, at, text: what.said.text, pictures: what.said.pictures, from: [item] })
    else if (what.replied) {
      const { text, thinking, spent } = what.replied
      const said = text.trim() !== ''
      if (thinking.trim()) addPart(rows, `work-${n}`, { key: `thinking-${n}`, kind: 'thinking', text: thinking, line }, item)
      if (said) rows.push({ key: `reply-${n}`, kind: 'reply', line, at, text, cut: '', spent, from: [item] })
      what.replied.calls.forEach((call, i) => {
        const part = { key: `step-${n}-${i}`, kind: 'call', call, answer: null, at, line }
        addPart(rows, `work-${n}${said ? '-b' : ''}`, part, item)
        calls.set(call.id, { part, row: rows.at(-1) })
      })
      n++
    } else if (what.cut) rows.push({ key: `reply-${n++}`, kind: 'reply', line, at, text: what.cut.text, cut: what.cut.why, from: [item] })
    else if (what.answered) {
      const asked = calls.get(what.answered.call)
      if (!asked) continue
      const { ok, text, pictures } = what.answered
      asked.part.answer = { ok, text, at, ...(pictures && { pictures }) }
      asked.row.from.push(item)
    } else if (what.failed) rows.push({ key: `failed-${line}`, kind: 'failed', text: what.failed.reason, pictures: what.failed.pictures, from: [item] })
    else if (what.barred) {
      const note = { key: `note-${line}`, kind: 'note', what: 'barred', text: what.barred.reason, from: [item] }
      const message = rows.findIndex(({ key }) => key === `said-${what.barred.line}`)
      rows.splice(message < 0 ? rows.length : message + 1, 0, note)
    } else {
      const [[name, values]] = Object.entries(what)
      // The same is read again when the chat gets more tools.
      if (name === 'rules_cut' && rules === (rules = JSON.stringify(values))) continue
      rows.push({ key: `note-${line}`, kind: 'note', what: name, text: values.text ?? '', values, from: [item] })
    }
  }
  const before = new Map(old.map((row) => [row.key, row]))
  return rows.map((row) => {
    const same = before.get(row.key)
    return same && same.from.length === row.from.length && same.from.every((item, i) => item === row.from[i]) ? same : row
  })
}

export const isEmpty = (draft) => !draft.text && !draft.thinking && !draft.tools.length

/** The rows with the reply that is being written. `n` is the number of replies before it. */
export function withDraft(rows, draft, n) {
  if (isEmpty(draft)) return rows
  const all = rows.slice()
  const last = all.at(-1)
  if (last?.kind === 'work') all[all.length - 1] = { ...last, parts: last.parts.slice(), from: last.from.slice() }
  const said = draft.text.trim() !== ''
  if (draft.thinking.trim()) addPart(all, `work-${n}`, { key: `thinking-${n}`, kind: 'thinking', text: draft.thinking, live: !said && !draft.tools.length })
  if (said) all.push({ key: `reply-${n}`, kind: 'reply', text: draft.text, cut: '', live: true, from: [] })
  draft.tools.forEach((coming, i) => addPart(all, `work-${n}${said ? '-b' : ''}`, { key: `step-${n}-${i}`, kind: 'asked', ...coming }))
  return all
}

/** What the app may write below the end: of a page, of another program, or a word to the model. */
const BELOW = '(\\n\\[(end|end of web page|end of terminal|Space is getting short.*|You made this exact call.*)\\])*$'
/** How the answer to a call that did not go well begins or ends, if it is no failure. */
const ENDS = [
  ['denied', /^\[(The user did not allow this|Not allowed|Blocked by the hook of )/],
  ['skipped', /^\[Not run/],
  ['stopped', RegExp(`((^|\\n)\\[(stopped|The user stopped the work\\..*)\\]|^(The helper was stopped|(\\[From the MCP server .*\\n)?Stopped)\\.)${BELOW}`)],
  ['unknown', /(^|\n)\[(The app closed while this was running|The program ended before this was done)\.[^\n]*\]$/],
]

/** What the engine writes for a command that another program lets run in the background. */
const BEHIND = '[It runs in the background and is stopped when this answer ends.]'

/**
 * "running", "behind" (in the background, until the answer ends), "done", "failed", "denied" (by the person or a hook), "skipped",
 * "stopped" (by the person) or "unknown": without an
 * answer it only runs while the chat works. After a crash nobody knows how it ended.
 */
export function stateOf({ kind, answer, live }, working = true) {
  if (kind === 'thinking') return live ? 'running' : 'done'
  if (!answer) return working ? 'running' : 'unknown'
  if (answer.text.endsWith(BEHIND)) return 'behind'
  if (answer.ok) return 'done'
  return ENDS.find(([, end]) => end.test(answer.text))?.[0] ?? 'failed'
}

/** The part that is at work: the first call without an answer, or the one that the model writes. */
export const busyIn = (parts, state) => (state === 'running' ? parts.find(({ kind, answer }) => kind === 'call' && !answer) : state === 'writing' ? parts.findLast(({ kind }) => kind === 'asked') : undefined)

/**
 * Where the talk says that it works, so that it says so once: in the "step" at work, below the "reply" that is written, or
 * at the "end", where the next words come. "" if it does not work, or waits for the person, whom the question tells.
 */
export function workPlace(state, last) {
  if (!['in_line', 'reading', 'retrying', 'writing', 'running'].includes(state)) return ''
  if (last?.kind === 'work' && busyIn(last.parts, state)) return 'step'
  return state === 'writing' && last?.kind === 'reply' && last.live ? 'reply' : 'end'
}

/** The title of a call. For an action on a page it has only a number or "[…]". The first line of the answer, which is ours, has the name. */
export function titleIn({ tool, title }, answer) {
  const [, name] = /^[^\n]*\n(?:Clicked|The mouse is over|Typed into|Chose ".*" in|Pressed .* in|Set) [^"\n]*"(.*)"(?: to ".*")?\.\n/.exec(answer?.ok && tool === 'browser_act' ? answer.text : '') ?? []
  return name ? title.replace(/ \[(?:\d+|…)\](?!.* \[(?:\d+|…)\])/, () => ` "${name}"`) : title
}

/** The result that the item in `line` brought: { name, title, first }. Null if the chat had it before. */
export function newResult(items, line) {
  const calls = new Map()
  const known = new Set()
  for (const { what, line: now } of items) {
    for (const call of what.replied?.calls ?? []) if (call.tool === 'artifact') calls.set(call.id, valuesOf(call))
    const made = what.answered?.ok && calls.get(what.answered.call)
    if (!made) continue
    if (now === line) return known.has(made.name) ? null : { name: made.name, title: made.title || made.name, first: !known.size }
    known.add(made.name)
  }
  return null
}

const GROUPS = { read: 'looked', list: 'looked', search: 'looked', write: 'changed', edit: 'changed', run: 'ran', todo: 'planned' }

/** How often what was done: { looked, changed, ran, used, planned, failed, denied, halfway }. "changed" counts files. */
export function count(parts, working) {
  const all = { looked: 0, changed: 0, ran: 0, used: 0, planned: 0, failed: 0, denied: 0, halfway: 0 }
  const files = new Set()
  for (const part of parts) {
    if (part.kind === 'thinking') continue
    const tool = part.call?.tool ?? part.tool
    const group = Object.hasOwn(GROUPS, tool) ? GROUPS[tool] : 'used'
    const state = stateOf(part, working)
    if (state === 'running' || state === 'skipped') continue
    if (state === 'failed' || state === 'denied') all[state]++
    if (state === 'stopped' || state === 'unknown') all.halfway++
    if (group !== 'changed') all[group] += state !== 'denied'
    else if (state === 'done') files.add(valuesOf(part.call).path)
  }
  all.changed = files.size
  return all
}

/** The arguments of a call as an object, whatever the model wrote. */
export function valuesOf(call) {
  try {
    const values = JSON.parse(call.arguments)
    return values && typeof values === 'object' ? values : {}
  } catch {
    return {}
  }
}

/** Whether the model still gets pictures of this chat. */
export function hasPictures(items) {
  const from = items.findLastIndex(({ what }) => what === 'hidden') + 1
  return items.slice(from).some(({ what }) => (what.said ?? what.answered)?.pictures?.length)
}

const COPIED = /^\[(The user has a quick side question|You are now a helper)/
/** Side chats and some helpers start with a copy of the other chat. This is where their own part begins, or 0. */
export const ownStart = (items) => items.findLastIndex(({ what }) => COPIED.test(what.reminded?.text)) + 1

/** The last thing a helper says is its report. What it took over from the other chat is none. */
export const reportIn = (items) => items.slice(ownStart(items)).findLast(({ what }) => what.replied?.text.trim())?.what.replied.text ?? ''

/** Titles of the helpers that the model sent off itself, for `plainTitle`. Their reports are results of its steps. */
export function ownHelpers(items) {
  const calls = items.flatMap(({ what }) => what.replied?.calls ?? []).filter(({ tool }) => tool === 'helper')
  return calls.map(valuesOf).map(({ role, task }) => helperTitle(role, task))
}

/** The rows with one for each helper {id, at}, in order of time. A chat does not record what the person hands over. */
export function withHelpers(rows, helpers) {
  const all = rows.slice()
  for (const helper of helpers) {
    // What is still written has no time and comes last.
    const n = all.findIndex(({ from: [item] }) => !item || item.at > helper.at)
    all.splice(n < 0 ? all.length : n, 0, { key: `helper-${helper.id}`, kind: 'helper', id: helper.id, from: [helper] })
  }
  return all
}

/** What the person wrote in the first message of a helper, without what the engine says around it. */
export const taskOf = (text) => /^You are a helper\.[^]*?\n\nYour task:\n([^]*?)\n\nEnd with a report/.exec(text)?.[1] ?? text

/** Earlier versions wrote "@review" where it is "/review" now. */
export const plainTitle = (title) => title.replace(/^@/, '/')

/** The title that the engine gives the chat of a helper. Compare it with `plainTitle` of one. */
export function helperTitle(role, task) {
  const first = String(task ?? '').split('\n').find((line) => line.trim()) ?? ''
  return `/${role} ${[...first.trim()].slice(0, 80).join('')}`
}
