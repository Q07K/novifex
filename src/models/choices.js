// The models the person can choose from: every saved server with what it offers right now.
import { state } from '../store.js'
import { language } from '../words.js'
import { lookAt, seen, sorted, trouble } from './check.js'
import { say } from './findings.js'

/** Older than this, a list may be wrong: people start their servers with another model. */
const FRESH = 60_000

export const look = (again = false) =>
  Promise.all((state.settings.values.servers ?? []).filter(({ address }) => again || !(Date.now() - seen[address]?.at < FRESH)).map(lookAt))

/** [{ address, models, problem }]. A saved model stays in the list while its server does not answer. */
export function choices() {
  return (state.settings.values.servers ?? []).map(({ address, model }) => {
    const report = seen[address]?.report
    const problem = report && trouble(report)
    const models = sorted(report?.models ?? [])
    return { address, problem: problem ? say(problem, language.value).text : '', models: model && !models.includes(model) ? [model, ...models] : models }
  })
}
