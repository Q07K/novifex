import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'

const stand = {
  'engine.js': 'export const on = () => () => {}; export const ask = async () => {}',
  'layout.js': 'export const first = true; export const layout = { tabs: [] }',
}
registerHooks({
  resolve(name, context, next) {
    const found = context.parentURL?.includes('/src/') && Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
globalThis.BroadcastChannel = class { postMessage() {} }
const { replyOf } = await import('../src/app-tools.js')

test('an answer of the app is words, or words with pictures', async () => {
  assert.deepEqual(await replyOf(() => 'a page'), { ok: true, text: 'a page', pictures: [] })
  assert.deepEqual(await replyOf(async () => ({ text: 'a page', pictures: ['x.jpg'] })), { ok: true, text: 'a page', pictures: ['x.jpg'] })
  assert.deepEqual(await replyOf(() => { throw Error('no') }), { ok: false, text: 'no', pictures: [] })
})
