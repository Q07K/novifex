// Orders to the engine and events from it. The shapes are in src-tauri/wire/src.
import { tell, watch } from './host.js'

const VERSION = 1
const waiting = new Map()
const listeners = new Map()
// Every window counts for itself, so the numbers must not meet.
let next = Math.floor(Math.random() * 2 ** 20) * 2 ** 32
let seen = 0
/** engine-words.js sets it. It cannot be imported here, because it needs the settings, which come from the engine. */
let translate = (text) => text
export const translateWith = (work) => void (translate = work)

/** `message` is for the person. `said` is what the engine said, for code and for the model. */
const refusal = (said) => Object.assign(Error(translate(said)), { said })

/** {a: {b: x}} → ["a.b", x], and {a: "b"} → ["a.b", undefined]. */
export function unpack(value, depth = 2) {
  const names = []
  while (names.length < depth) {
    if (typeof value === 'string') return [[...names, value].join('.'), undefined]
    const keys = value && typeof value === 'object' && !Array.isArray(value) ? Object.keys(value) : []
    if (keys.length !== 1) break
    names.push(keys[0])
    value = value[keys[0]]
  }
  return [names.join('.'), value]
}

/** `on('chat.item', fn)`. Returns a function that stops listening. */
export function on(name, listener) {
  if (!listeners.has(name)) listeners.set(name, new Set())
  listeners.get(name).add(listener)
  return () => listeners.get(name).delete(listener)
}

function emit(name, value) {
  for (const listener of listeners.get(name) ?? []) listener(value)
}

const single = new Set(['done', 'refused', 'changed', 'notice'])

function hear(line) {
  if (line.engine) {
    // Its orders are lost with it.
    for (const { refuse } of waiting.values()) refuse(refusal('The engine ended before it answered.'))
    waiting.clear()
    seen = 0
    return emit('engine', line.engine)
  }
  if (line.window?.close) return emit('close', line.window.close)
  if (line.window?.gone) return emit('window_gone', line.window.gone)
  if (line.window?.frame) return emit('frame', line.window.frame)
  if (line.window) return emit('window', { from: line.window.from, message: JSON.parse(line.window.message) })
  if (seen && line.n !== seen + 1) emit('gap', line.n)
  seen = line.n
  const [first] = Object.keys(line.event)
  const [name, value] = unpack(line.event, single.has(first) ? 1 : 2)
  if (name === 'done' || name === 'refused') {
    const order = waiting.get(value.id)
    waiting.delete(value.id)
    if (name === 'refused') order?.refuse(refusal(value.why))
    else order?.done(unpack(value.answer)[1])
  } else emit(name, value)
}

/**
 * `ask('chat', 'list')` or `ask('chat', 'send', {chat, text})`. Resolves with the inside of the answer, so
 * {"chat": {"list": [...]}} gives the list. Rejects with an Error whose `message` is meant for the person; what the
 * engine said word for word is in its `said`. `take` gets the answer before the next event is heard. A promise would come
 * later, and an answer about something that changes would hide those events.
 */
export async function ask(area, name, values, take = (answer) => answer) {
  const id = next++
  const answer = new Promise((done, refuse) => waiting.set(id, { done: (value) => done(take(value)), refuse }))
  // The caller sees it through the answer. Without this, a failed tell would leave a second, unseen rejection.
  answer.catch(() => {})
  const command = name === undefined ? area : { [area]: values === undefined ? name : { [name]: values } }
  try {
    await tell({ id, do: command })
  } catch (error) {
    waiting.delete(id)
    throw refusal(error?.message ?? String(error))
  }
  return answer
}

/** Asks an engine that has just started, and the only place with the number of what both sides understand. */
export const hello = () => ask({ hello: { app: 'novifex', version: VERSION } })

export async function connect() {
  await watch(hear)
  return hello()
}
