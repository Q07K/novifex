// What the model servers say, and checks of them. A check goes on while the person looks at something else, so all of
// this lives here and not in a component.
import { reactive, ref } from 'vue'
import { ask, on } from '../engine.js'
import { attempt, readSettings, saveSettings, state } from '../store.js'
import { repair } from './address.js'
import { worst } from './findings.js'
import { saving } from './save.js'

export const STEPS = ['look', 'answer', 'tools', 'result', 'many']
/** Stands for a key that only the engine knows. */
export const SAVED = '(saved)'

/** By address: { model, running, step, since, findings, report, stopped, error }. */
export const checks = reactive({})
/** What saved servers said the last time, by address: { looking, at, report }. */
export const seen = reactive({})
/** The address of a server whose form should open at the number of requests at the same time. The form empties it. */
export const toAtOnce = ref('')

on('model.checking', ({ address, step, findings }) => {
  if (checks[address]?.running) Object.assign(checks[address], { step, findings, since: Date.now() })
})

/** Without a key or a window, the engine takes what is saved with the address. */
export async function startCheck({ address, key = null, model, window = null }) {
  checks[address] = { model, running: true, step: 'look', since: Date.now(), findings: [], report: null, stopped: false, error: '' }
  const check = checks[address]
  try {
    check.report = await ask('model', 'check', { address, key, model, window })
    check.findings = check.report.findings
    if (savedServer(address) && !check.stopped) {
      remember(address, check.report)
      await keepResult(address, worst(check.findings) === 'bad' ? model : undefined)
    }
  } catch (error) {
    check.error = error.message
  }
  check.running = false
}

/** `failed` is the model whose check went badly. It stays with the server, so that the list still says it tomorrow. */
async function keepResult(address, failed) {
  if (savedServer(address)?.failed === failed) return
  await readSettings()
  await saveSettings({ servers: state.settings.values.servers.map((server) => (server.address === address ? { ...server, failed } : server)) })
}

export function stopCheck(address) {
  checks[address].stopped = true
  return ask('model', 'stop', { address })
}

/** Only looks at a server: Report of wire/src/model.rs. If it cannot be used, a finding "reach.…" says why. */
export const look = ({ address, key = null, model = '' }) => ask('model', 'check', { address, key, model, quick: true })

export const trouble = (report) => report.findings.find(({ id }) => id.startsWith('reach.'))

/** Problems of something that at least is a model server say more than those of a wrong address. */
const CLOSE = ['reach.key', 'reach.badkey', 'reach.empty', 'reach.loading', 'reach.silent', 'reach.status']

/**
 * Tries the addresses that may be meant: { address, report, problem }, or undefined if it cannot be an address or nobody
 * waits any more. `isOver` says that.
 */
export async function seek(typed, key = null, isOver = () => false) {
  let best
  let gone = ''
  for (const address of repair(typed)) {
    const { host } = new URL(address)
    // Another path on a computer that does not answer is only another wait.
    if (host === gone) continue
    const report = await look({ address, key })
    if (isOver()) return
    const problem = trouble(report)
    if (['reach.nobody', 'reach.away'].includes(problem?.id)) gone = host
    const close = !problem || CLOSE.includes(problem.id)
    if (!best || close) best = { address, report, problem }
    if (close) break
  }
  return best
}

export function remember(address, report) {
  // Only a whole check counts the requests of a server that does not tell.
  const { at_once } = seen[address]?.report ?? {}
  seen[address] = { looking: false, at: Date.now(), report: { ...report, at_once: report.at_once ?? at_once } }
}

/** Asks a saved server what it has. */
export async function lookAt({ address, model }) {
  if (seen[address]?.looking) return
  seen[address] = { at: 0, report: null, ...seen[address], looking: true }
  const report = await attempt(() => look({ address, model }))
  if (report) remember(address, report)
  else seen[address].looking = false
}

export const savedServer = (address) => state.settings.values.servers?.find((server) => server.address === address)

/** `change` gets a copy of { servers, roles } and changes it. The first server is the default. */
export const saveServers = (change) => saving(async () => {
  // Another window may have changed them in the meantime.
  await readSettings()
  const { servers, roles } = JSON.parse(JSON.stringify(state.settings.values))
  const values = { servers, roles }
  change(values)
  if (!Object.keys(values.roles).length) values.roles = null
  await saveSettings(values)
})

/** Puts a server first, so that new chats start with it. */
export function putFirst(values, server) {
  values.servers = [server, ...values.servers.filter(({ address }) => address !== server.address)]
  delete values.roles.chat
}

/** Those that cannot chat come last. */
export function sorted(models) {
  const last = (name) => /embed|rerank|whisper|bge-/i.test(name)
  return [...models].sort((a, b) => last(a) - last(b))
}
