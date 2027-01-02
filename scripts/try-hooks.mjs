// Runs the hooks of a real plugin in a chat with the model for tests, and shows what came of them. Not part of `node --test`.
//   node scripts/try-hooks.mjs <path of novifex.exe> <folder of the plugin> <empty folder>
// The empty folder can already have a folder `work` to work in and a folder `person` that is the home of the person.
// Hooks get that home instead of the real one, no keys of other programs, and no way to the network.
import { spawn } from 'node:child_process'
import { mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { fakeModel } from './fake-model.mjs'

const [program, plugin, base] = process.argv.slice(2).map((path) => resolve(path))
const [home, work, person] = ['home', 'work', 'person'].map((name) => join(base, name))
rmSync(home, { recursive: true, force: true })
for (const folder of [home, work, person]) mkdirSync(folder, { recursive: true })

const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^(CLAUDE|ANTHROPIC|CODEX|OPENAI|NOVIFEX|SILOROOT)|KEY|TOKEN|SECRET/i.test(name)))
const nowhere = 'http://127.0.0.1:9'
Object.assign(env, { NOVIFEX_HOME: home, USERPROFILE: person, HOME: person, VIEWER_AUTOSTART_DRY: '1', HTTP_PROXY: nowhere, HTTPS_PROXY: nowhere, ALL_PROXY: nowhere, NO_PROXY: '127.0.0.1', PIP_NO_INDEX: '1' })

const sleep = (ms) => new Promise((done) => setTimeout(done, ms))
const child = spawn(program, ['serve'], { env })
child.stderr.on('data', (data) => console.log('stderr:', String(data).trim().slice(0, 300)))
const gone = new Promise((done) => child.on('exit', done))
const [waiting, listeners, notices] = [new Map(), new Set(), []]
let [id, rest] = [0, '']
child.stdout.on('data', (data) => {
  const lines = (rest += data).split('\n')
  rest = lines.pop()
  for (const { event } of lines.map((line) => JSON.parse(line))) {
    const end = event.done ?? event.refused
    if (end) waiting.get(end.id)?.(event)
    else if (event.notice) notices.push(event.notice.text)
    else for (const listener of listeners) listener(event)
  }
})
const ask = (what) => new Promise((done, fail) => {
  waiting.set(++id, (event) => (event.done ? done(event.done.answer) : fail(Error(event.refused.why))))
  child.stdin.write(`${JSON.stringify({ id, do: what })}\n`)
})
/** Waits until a chat rests and stays so for a moment. A hook that runs behind can wake it. */
async function untilItRests(chat) {
  let state = ''
  let since = Date.now()
  const listener = ({ chat: event }) => event?.card?.id === chat && event.card.state !== state && ([state, since] = [event.card.state, Date.now()])
  listeners.add(listener)
  for (const end = Date.now() + 60_000; Date.now() < end; await sleep(20)) if (['idle', 'failed', 'stopped'].includes(state) && Date.now() - since > 1500) break
  listeners.delete(listener)
  return { state, at: since }
}

const model = await fakeModel()
const SCRIPT = ['call write {"path":"made.txt","content":"hello\\n"}', 'call run {"command":"echo hi"}', 'call helper {"role":"explore","task":"say Found."}', 'say Finished.'].join('\n')
async function run() {
  const [first, began] = [model.requests.length, Date.now()]
  const answer = await ask({ chat: { start: { folder: work, text: SCRIPT, server: model.address, model: 'fake-model', mode: 'all', with: ['helper'] } } })
  const chat = answer.chat.started.chat
  const { state, at } = await untilItRests(chat)
  const lines = readFileSync(join(home, 'chats', `${chat}.jsonl`), 'utf8').trim().split('\n').map((line) => JSON.parse(line))
  return { chat, state, took: at - began, lines, requests: model.requests.slice(first) }
}

try {
  const without = await run()
  await ask({ extend: { add_plugin: { path: plugin } } })
  const name = readdirSync(join(home, 'plugins'))[0] ?? basename(plugin)
  await ask({ extend: { turn: { kind: 'plugin', name, on: true, folder: work } } })
  const list = (await ask({ extend: { list: { folder: work } } })).extend
  const found = (list.list ?? list).plugins.find((one) => one.name === name)
  console.log(`${name} ${found.version}: ${found.hooks.length} hooks`)
  for (const { on, matcher, unused } of found.hooks) console.log(`  ${on} ${matcher}${unused ? ` (not used: ${unused})` : ''}`)

  const { chat, state, took, lines, requests } = await run()
  console.log(`\nThe chat ended as "${state}" after ${took} ms. Without the plugin it took ${without.took} ms.`)
  console.log('\nWhat hooks said to the model:')
  for (const { line } of lines) if (line.type === 'hooked') console.log(`  ${line.event}: ${line.text.length} characters: ${JSON.stringify(line.text.slice(0, 160))}`)
  const isHelper = ({ messages }) => JSON.stringify(messages).includes('You are a helper.')
  const has = (request) => JSON.stringify(request?.messages ?? '').includes('[Hook of the plugin')
  const main = requests.filter((request) => !isHelper(request))
  console.log(`\nIn the first request: ${has(main[0])}, in the first one of the helper: ${has(requests.find(isHelper))}`)
  const grows = main.filter(({ tools }) => tools?.length).every(({ messages }, n, all) => !n || JSON.stringify(messages.slice(0, all[n - 1].messages.length)) === JSON.stringify(all[n - 1].messages))
  console.log(`Each request begins with the one before: ${grows}`)
  console.log('\nNotices:', notices.length ? '' : 'none')
  for (const text of notices) console.log(`  ${text.slice(0, 600)}`)
  const sum = (key) => lines.reduce((all, { line }) => all + (line.usage?.[key] ?? 0), 0)
  const spent = lines.map(({ line }) => line.usage).filter(Boolean)
  console.log(`\nChat ${chat}: ${spent.length} replies, tokens`, Object.fromEntries(Object.keys(spent[0] ?? {}).filter((key) => typeof spent[0][key] === 'number').map((key) => [key, sum(key)])))
} catch (error) {
  console.log('Failed:', error.stack)
  process.exitCode = 1
}
const ending = Date.now()
child.stdin.end()
await Promise.race([gone, sleep(8000).then(() => child.kill())])
console.log(`The engine ended ${Date.now() - ending} ms after it was told to.`)
model.close()
