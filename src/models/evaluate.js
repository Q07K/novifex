// What this window knows about the model tests. It outlives the pane, so that a test can go on without it.
import { reactive } from 'vue'
import { ask, on } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { notice } from '../store.js'
import { t } from './evaluate-words.js'

export const tests = reactive({
  ready: false,
  /** Why nothing can be shown, or ''. */
  broken: '',
  tasks: [],
  records: [],
  /** The task at work, or null. */
  now: null,
  /** Why the last tests ended early, or ''. */
  ended: '',
  /** How many panes show this. */
  panes: 0,
})

function add(records) {
  const known = new Set(tests.records.map((r) => r.chat))
  tests.records.push(...records.filter((r) => !known.has(r.chat)))
}

export async function load() {
  tests.broken = ''
  try {
    const [tasks, records, now] = await Promise.all(['tasks', 'records', 'now'].map((name) => ask('evaluate', name)))
    tests.tasks = tasks
    // An event may have been faster than the answer.
    const newer = tests.records.splice(0)
    add(records)
    add(newer)
    if (!tests.now) tests.now = now
    tests.ready = true
  } catch (error) {
    tests.broken = error.message
  }
}

export const stop = () => ask('evaluate', 'stop')

/** The tasks of the order run in the background. Resolves when the first one is about to start. */
export const run = (order) => ask('evaluate', 'run', order)

on('evaluate.started', (now) => {
  tests.now = now
  tests.ended = ''
})
on('evaluate.record', (record) => add([record]))
on('evaluate.finished', ({ problem }) => {
  if (problem && !tests.panes) notice(t('endedEarly', { why: fromEngine(problem) }))
  else if (!tests.panes) notice(t('allDone', { model: tests.now?.model }), 'done')
  tests.ended = problem ?? ''
  tests.now = null
})
on('engine', ({ again }) => {
  tests.now = null
  if (again && tests.panes) load()
})
