// What a new chat offers and says before it starts. Only rules, so that they can be tested without a screen.
import { keyOf } from '../projects/rules.js'

const MANY = 10

/** The folders to choose from, each once: `first`, then those of the projects, newest first. More than ten only if they are pinned. */
export function offered(first, projects) {
  const all = new Map(first.map((folder) => [keyOf(folder), folder]))
  for (const { key, folder, pinned } of projects) if (!all.has(key) && (pinned || all.size < MANY)) all.set(key, folder)
  return [...all.values()]
}

/** By the name of the finding. The others mean that nobody can be reached. */
const STANDS = {
  'reach.silent': 'serverSilent',
  'reach.loading': 'serverLoads',
  'reach.key': 'serverKey',
  'reach.badkey': 'serverBadKey',
  'reach.empty': 'serverEmpty',
  'reach.status': 'serverFails',
  // Something is there, but it speaks another language.
  'reach.page': 'serverOther',
  'reach.missing': 'serverOther',
  'reach.other': 'serverOther',
}

/** The name in texts.js of how a model server stands. `said` is that of `seen` in models/check.js, `problem` its trouble. */
export function standOf(said, problem) {
  if (!said?.report) return said?.looking === false ? 'serverUnsure' : 'serverAsked'
  return problem ? (STANDS[problem.id] ?? 'serverAway') : 'serverThere'
}
