// What the details of a plugin say about its hooks.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fakeModel } from '../scripts/fake-model.mjs'
import { stateOf } from '../src/chat/rows.js'
import { grouped, runs, usable } from '../src/extend/hooks.js'

const hook = (on, command, more) => ({ on, matcher: '', command, ...more })
const unused = (on, command, why) => hook(on, command, { unused: why })

test('a plugin with nothing but hooks can be turned on', () => {
  const plugin = (...hooks) => ({ name: 'p', hooks })
  assert.equal(usable(plugin(hook('Stop', 'a')), [], []), true)
  assert.equal(usable(plugin(unused('Stop', 'a', 'kind')), [], []), false)
  assert.equal(usable(plugin(), [], []), false)
  assert.equal(usable(plugin(), [{}], []), true)
  assert.equal(usable(plugin(), [], [{}]), true)
  // An older engine does not tell of them.
  assert.equal(usable({ name: 'p' }, [], []), false)
})

test('hooks stand below the time at which they run, and the others below the reason', () => {
  const [a, b, c] = [hook('Stop', 'a'), hook('SessionStart', 'b'), hook('Stop', 'c', { wakes: true })]
  const [d, e, f] = [unused('Setup', 'd', 'event'), unused('Stop', 'e', 'kind'), unused('Setup', 'f', 'event')]
  const hooks = [a, d, b, e, c, f]
  assert.deepEqual(runs({ hooks }), [a, b, c])
  assert.deepEqual(grouped(hooks), { used: [['Stop', [a, c]], ['SessionStart', [b]]], unused: [['event', [d, f]], ['kind', [e]]] })
  assert.deepEqual(grouped([]), { used: [], unused: [] })
})

test('there are words for every time and every reason of the engine', () => {
  const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8')
  const config = read('src-tauri/engine/src/hooks/config.rs')
  const times = [...config.matchAll(/^\s+(?:Self|On)::(\w+) => "\1",$/gm)].map(([, name]) => name)
  const reasons = [...read('src-tauri/engine/src/extend.rs').matchAll(/Why::\w+ => "(\w+)"/g)].map(([, name]) => name)
  assert.equal(times.length, 10)
  assert.equal(reasons.length, 6)
  const words = read('src/extend/PluginHooks.vue')
  for (const name of [...times, ...reasons]) assert.equal(words.split(`\n    ${name}: '`).length, 3, `${name} in two languages`)
})

test('a hook with an if is left out because its time has nothing to do with a tool', () => {
  const words = readFileSync(new URL('../src/extend/PluginHooks.vue', import.meta.url), 'utf8')
  const [en, ko] = [...words.matchAll(/\n    if: '(.*)',/g)].map(([, text]) => text)
  assert.match(en, /about a tool/)
  assert.match(ko, /도구/)
})

test('a call that a hook has stopped is no failure', () => {
  const state = (text) => stateOf({ kind: 'call', answer: { ok: false, text } })
  assert.equal(state('[Blocked by the hook of p: Not this file.]'), 'denied')
  assert.equal(state('[Not run: the hook of p wants the user to decide, but this chat can only look and does not ask. Why.]'), 'skipped')
})

test('the model for tests does not read the words of hooks as its script', async () => {
  const model = await fakeModel()
  const say = async (...messages) => {
    const body = JSON.stringify({ messages: messages.map(([role, content]) => ({ role, content })) })
    const answer = await fetch(`${model.address}/chat/completions`, { method: 'POST', body })
    const text = await answer.text()
    return [...text.matchAll(/"content":"([^"]*)"/g)].map(([, part]) => part).join('')
  }
  const hooked = '[Hook of the plugin p, SessionStart]\nsay No\n\nsay Never\n[end of the hook]'
  assert.equal(await say(['user', `say Yes\n\n${hooked}`]), 'Yes')
  assert.equal(await say(['user', `${hooked}\n\nsay Yes`]), 'Yes')
  assert.equal(await say(['user', 'say One\nsay Two'], ['assistant', 'One'], ['user', hooked]), 'Two')
  await model.close()
})
