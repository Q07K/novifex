// Turns the records of model tests into what the screen shows. Shapes are in src-tauri/wire/src/evaluate.rs.

const sum = (list, of) => list.reduce((all, one) => all + of(one), 0)
const mean = (list, of) => (list.length ? sum(list, of) / list.length : 0)

function split(list, by) {
  const parts = new Map()
  for (const one of list) {
    const key = by(one)
    if (!parts.has(key)) parts.set(key, [])
    parts.get(key).push(one)
  }
  return parts
}

function median(list) {
  const known = list.filter((n) => n != null).sort((a, b) => a - b)
  return known.length ? known[Math.floor(known.length / 2)] : null
}

/** 0 to 100 for one run. */
export const pointsOf = (record) => (record.checks ? (100 * record.passed) / record.checks : 0)

/** Every task counts the same, however often it ran. */
const overTasks = (records, of) => mean([...split(records, (r) => r.task).values()], (runs) => mean(runs, of))

/** 0 to 100 over all tasks in these records. */
export const points = (records) => overTasks(records, pointsOf)

/** By task: { runs, points, seconds }. */
export function byTask(records) {
  const tasks = {}
  for (const [task, runs] of split(records, (r) => r.task)) tasks[task] = { runs: runs.length, points: mean(runs, pointsOf), seconds: mean(runs, (r) => r.seconds) }
  return tasks
}

/** "llama.cpp b6000" */
export const program = ({ about }) => [about?.kind, about?.version].filter(Boolean).join(' ')

/**
 * One entry for each model. The same model on another server, with other settings, with another window or made smaller in
 * another way is another entry, because all of that changes what it can do. The best comes first, but below those that
 * did more tasks: one easy task says little.
 */
export function models(records) {
  const setting = (r) => JSON.stringify([r.server, r.model, r.window, r.about?.quant || '', r.asked ?? {}])
  const groups = [...split(records, setting)].map(([key, runs]) => {
    const { server, model, window, about, asked } = runs.at(-1)
    const tasks = byTask(runs)
    const often = Object.values(tasks).map((task) => task.runs)
    return {
      key, server, model, window, about, asked, tasks,
      records: runs,
      /** Every program and version that ran behind the address, as far as it is known, the newest first. */
      programs: [...new Set(runs.map(program).filter(Boolean).reverse())],
      points: points(runs),
      /** Fewest and most runs of one task. */
      often: [Math.min(...often), Math.max(...often)],
      finished: runs.filter((r) => r.finished).length,
      seconds: overTasks(runs, (r) => r.seconds),
      speed: median(runs.map((r) => r.speed)),
      firstWord: median(runs.map((r) => r.first_word)),
      calls: sum(runs, (r) => r.calls),
      failed: sum(runs, (r) => r.failed_calls),
    }
  })
  const did = (group) => Object.keys(group.tasks).length
  return groups.sort((a, b) => did(b) - did(a) || b.points - a.points)
}

/** The points of each of these models over the tasks that all of them have done. */
export function sideBySide(groups) {
  const common = Object.keys(groups[0]?.tasks ?? {}).filter((task) => groups.every((g) => g.tasks[task]))
  return { common, points: groups.map((g) => mean(common, (task) => g.tasks[task].points)) }
}

/** The days on which tests ran, the newest first. `at` is any moment of that day. */
export function byDay(records) {
  const day = (r) => new Date(r.at).toDateString()
  return [...split(records, day).values()]
    .map((runs) => ({ at: runs[0].at, runs: runs.length, tasks: Object.keys(byTask(runs)).length, points: points(runs), engine: runs.at(-1).engine }))
    .sort((a, b) => b.at - a.at)
}

/** How many jobs a model had in real work, and how many it finished without a check. See `Worked` in the wire. */
export const jobs = (worked) => worked.finished + worked.stopped + worked.failed + worked.open
export const unchecked = (worked) => worked.finished - worked.passed - worked.refuted

/** How long these tasks will take, in seconds, and whether that comes from earlier runs of the same model. */
export function guess(tasks, chosen, times, { server, model }, records) {
  const rough = (ids) => sum(ids, (id) => 60 * (tasks.find((task) => task.id === id)?.minutes ?? 0))
  const earlier = records.filter((r) => r.server === server && r.model === model)
  const expected = rough(earlier.map((r) => r.task))
  const pace = expected ? sum(earlier, (r) => r.seconds) / expected : 1
  return { seconds: rough(chosen) * times * pace, known: expected > 0 }
}

/** A table that other programs show as a table and people can read as it is. */
export function asText(head, rows) {
  const line = (cells) => `| ${cells.map((cell) => String(cell).replaceAll('|', '\\|')).join(' | ')} |`
  return [line(head), line(head.map(() => '---')), ...rows.map(line)].join('\n')
}
