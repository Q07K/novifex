// Talks to `novifex serve` the way src-tauri/src/engine.rs does and measures. Not part of `node --test`.
//   node scripts/try-serve.mjs <path of novifex.exe> <case> <empty folder>
// It must run with an empty home (NOVIFEX_HOME is set here to a folder inside the given one).
import { spawn } from 'node:child_process'
import { mkdirSync, readFileSync, rmSync, writeFileSync, chmodSync } from 'node:fs'
import { createServer } from 'node:net'
import { join } from 'node:path'
import { fakeModel } from './fake-model.mjs'

const [, , program, which, base] = process.argv
const [home, work] = [join(base, `home-${which}`), join(base, `work-${which}`)]
for (const folder of [home, work]) {
  rmSync(folder, { recursive: true, force: true })
  mkdirSync(folder, { recursive: true })
}
const since = Date.now()
const log = (...all) => console.log(`${((Date.now() - since) / 1000).toFixed(2)} s`, ...all)
const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

const child = spawn(program, ['serve'], { env: { ...process.env, NOVIFEX_HOME: home } })
child.stderr.on('data', (d) => log('stderr:', String(d).trim().slice(0, 300)))
let gone = false
child.on('exit', (code) => ((gone = true), log('the engine ended, code', code)))
const [waiting, listeners] = [new Map(), new Set()]
let id = 0
let rest = ''
child.stdout.on('data', (data) => {
  rest += data
  const lines = rest.split('\n')
  rest = lines.pop()
  for (const line of lines) {
    const { event } = JSON.parse(line)
    const end = event.done ?? event.refused
    if (end) waiting.get(end.id)?.(event)
    else for (const listener of listeners) listener(event)
  }
})
const ask = (what) => new Promise((done) => {
  waiting.set(++id, done)
  child.stdin.write(`${JSON.stringify({ id, do: what })}\n`)
})
const until = (fits) => new Promise((done) => {
  const listener = (event) => fits(event) && (listeners.delete(listener), done(event))
  listeners.add(listener)
})
const state = (chat, name) => until(({ chat: event }) => event?.card?.id === chat && event.card.state === name)
const idOf = (event) => (event.done ? event.done.answer.chat.started.chat : Promise.reject(Error(JSON.stringify(event))))

const { address } = await fakeModel(0)
const start = (text, more = {}) => ask({ chat: { start: { folder: work, text, server: address, model: 'fake-model', mode: 'all', ...more } } })

const cases = {
  // A server that takes the connection and never answers, for example one that is just loading a model.
  async silent() {
    const silent = createServer(() => {})
    await new Promise((done) => silent.listen(0, '127.0.0.1', done))
    const there = `http://127.0.0.1:${silent.address().port}/v1`
    const chat = await idOf(await start(`slow 300\nsay ${'word '.repeat(400)}`))
    await state(chat, 'writing')
    log('a chat writes')
    const help = ask({ chat: { help: { chat, role: 'explore', text: 'Look.', carry: false, server: there, model: 'm' } } }).then((e) => log('the order for a helper was answered:', JSON.stringify(e).slice(0, 160)))
    await sleep(100)
    const pressed = Date.now()
    log('the person presses stop')
    const stopped = state(chat, 'stopped').then(() => log(`the chat stopped ${((Date.now() - pressed) / 1000).toFixed(1)} s after the press`))
    await Promise.all([ask({ chat: { stop: { chat } } }), help, stopped])
    silent.closeAllConnections?.()
  },
  // The file of one chat cannot be written while another chat works.
  async unwritable() {
    // On a server of its own, or chat B would wait in line.
    const { address: second } = await fakeModel(0)
    const other = await idOf(await start(`slow 200\nsay ${'word '.repeat(400)}`, { server: second }))
    await state(other, 'writing')
    log('chat A writes a long reply')
    const asked = until(({ chat }) => chat?.ask)
    const chat = await idOf(await start('call run {"command":"echo hi"}', { mode: 'ask' }))
    const { chat: { ask: question } } = await asked
    chmodSync(join(home, 'chats', `${chat}.jsonl`), 0o444)
    log('chat B waits for an answer, and its file cannot be written any more')
    const failed = state(chat, 'failed')
    await ask({ chat: { decide: { ask: question.id, verdict: 'once', note: '' } } })
    await failed
    log('chat B failed; the person opens it')
    const answer = await Promise.race([ask({ chat: { open: { chat } } }), sleep(3000)])
    log('answer:', answer ? JSON.stringify(answer).slice(0, 200) : 'none')
    log('engine alive:', !gone)
    const lines = readFileSync(join(home, 'chats', `${other}.jsonl`), 'utf8').trim().split('\n')
    log('last line of chat A in its file:', lines.at(-1).slice(0, 120))
  },
}
// What src-tauri/src/engine.rs does: `tell` holds the lock until its line is written, and the reader needs the same lock
// for every line before it reads the next one. A big order meets big answers.
cases.lock = async () => {
  const small = await idOf(await start('say Hello.'))
  await Promise.race([state(small, 'idle'), sleep(2000)])
  const path = (name) => join(home, 'chats', `${name}.jsonl`)
  const long = Array.from({ length: 30 }, () => `${JSON.stringify({ at: Date.now(), line: { type: 'said', text: 'x'.repeat(10_000) } })}\n`).join('')
  for (const name of ['big1', 'big2']) writeFileSync(path(name), readFileSync(path(small), 'utf8') + long)
  child.stdout.removeAllListeners('data')
  let lock = Promise.resolve()
  const withLock = (work) => (lock = lock.then(work))
  let read = 0
  child.stdout.on('data', async (data) => {
    child.stdout.pause()
    read += data.length
    const lines = String(data).split('\n').length - 1
    for (let n = 0; n < lines; n++) await withLock(() => {})
    child.stdout.resume()
  })
  let told = 0
  const tell = (what) => withLock(() => new Promise((done) => child.stdin.write(`${JSON.stringify({ id: ++id, do: what })}\n`, done))).then(() => told++)
  const size = Number(process.argv[5] ?? 300_000)
  tell({ chat: { open: { chat: 'big1' } } })
  tell({ chat: { open: { chat: 'big2' } } })
  tell({ chat: { keep: { name: 'new', draft: { text: 'y'.repeat(size), pieces: [] } } } })
  for (const wait of [1, 5, 10]) {
    await sleep(wait * 1000)
    log(`${told} of 3 orders were taken, ${read} bytes read, engine alive: ${!gone}`)
  }
}
await cases[which]()
if (!gone) child.stdin.end()
await Promise.race([new Promise((done) => (gone ? done() : child.on('exit', done))), sleep(6000)])
if (!gone) child.kill()
process.exit(0)
