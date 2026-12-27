import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { test } from 'node:test'

// The store needs a window. Here it notes what was saved, and shows no errors.
globalThis.app = { saved: [], broken: false }
const store = `
  export const attempt = (work) => work().catch(() => {})
  export const saveSettings = async (values) => { if (app.broken) throw Error('no'); app.saved.push(values) }`
registerHooks({
  resolve: (name, context, next) => (name === '../store.js' ? { url: `data:text/javascript,${encodeURIComponent(store)}`, shortCircuit: true } : next(name, context)),
})
const { failures, last, save, saving } = await import('../src/models/save.js')

test('a page hears what became of every change', async () => {
  assert.equal(last.value, null)
  assert.equal(await save({ memory: true }), true)
  assert.deepEqual([app.saved, last.value], [[{ memory: true }], { saved: true }])
  // Two in a row are told twice.
  const before = last.value
  await save({ memory: false })
  assert.notEqual(last.value, before)

  app.broken = true
  assert.equal(await save({ memory: true }), false)
  assert.deepEqual([last.value, failures.value], [{ saved: false }, 1])
})

test('work that saves something else is told too, and fails as before', async () => {
  await saving(async () => {})
  assert.deepEqual(last.value, { saved: true })
  await assert.rejects(saving(async () => { throw Error('no') }), /no/)
  assert.deepEqual(last.value, { saved: false })
  // Only switches jump back.
  assert.equal(await save(async () => { throw Error('no') }), false)
  assert.equal(failures.value, 1)
})
