import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { test } from 'node:test'
import { reactive } from 'vue'
import { offered, standOf } from '../src/chat/start.js'
import { TEXTS } from '../src/models/findings.js'

// The words ask the settings for the language, and those come from the engine. Both are stand-ins.
const stand = { 'store.js': 'export const state = app.state', 'engine.js': 'export const translateWith = () => {}' }
registerHooks({
  resolve(name, context, next) {
    const found = Object.keys(stand).find((file) => name.endsWith(`/${file}`))
    return found ? { url: `data:text/javascript,${encodeURIComponent(stand[found])}`, shortCircuit: true } : next(name, context)
  },
})
const screen = reactive({ language: 'ko' })
globalThis.app = { state: { settings: { values: { screen } } } }
const { filesIn, sumOf, t } = await import('../src/chat/texts.js')

test('a new chat offers every project once, and no pinned one is left out', () => {
  const project = (folder, pinned = false) => ({ key: `${folder.toLowerCase().replaceAll('\\', '/')}/`, folder, pinned })
  const many = Array.from({ length: 14 }, (_, n) => project(`C:\\work\\p${n}`))
  const pinned = project('C:\\work\\old', true)
  assert.deepEqual(offered([], [project('C:\\a'), project('C:\\b')]), ['C:\\a', 'C:\\b'])
  // The folder of the tab is written as the tab has it. Otherwise the list would not know what is chosen.
  assert.deepEqual(offered(['c:/work/p1'], many.slice(0, 3)), ['c:/work/p1', 'C:\\work\\p0', 'C:\\work\\p2'])
  assert.equal(offered([], many).length, 10)
  assert.deepEqual(offered(['C:\\new'], [...many, pinned]).slice(-2), ['C:\\work\\p8', 'C:\\work\\old'])
  assert.deepEqual(offered([], []), [])
})

test('the bar of a new chat tells how the model server stands', () => {
  const report = {}
  assert.equal(standOf(undefined), 'serverAsked')
  assert.equal(standOf({ looking: true, report: null }), 'serverAsked')
  assert.equal(standOf({ looking: false, report: null }), 'serverUnsure')
  assert.equal(standOf({ looking: true, report }), 'serverThere')
  assert.equal(standOf({ report }, { id: 'reach.nobody' }), 'serverAway')
  assert.equal(standOf({ report }, { id: 'reach.page' }), 'serverOther')
  assert.equal(standOf({ report }, { id: 'reach.new' }), 'serverAway')
  for (const language of ['ko', 'en']) {
    screen.language = language
    const names = ['serverAsked', 'serverUnsure', 'serverThere', ...Object.keys(TEXTS).filter((id) => id.startsWith('reach.')).map((id) => standOf({ report }, { id }))]
    for (const name of names) assert.notEqual(t(name), name)
  }
})

test('the size of the changes is said in words', () => {
  const said = (language, sum) => {
    screen.language = language
    return [filesIn(sum), sumOf(sum)]
  }
  assert.deepEqual(said('ko', { files: 2, added: 11, removed: 2 }), ['파일 2개', '바뀐 파일 2개, 11줄 더하고 2줄 지움'])
  assert.deepEqual(said('ko', { files: 1, added: 0, removed: 0 }), ['파일 1개', '바뀐 파일 1개'])
  assert.deepEqual(said('en', { files: 1, added: 1200, removed: 0 }), ['1 file', '1 file changed, lines added: 1,200, removed: 0'])
  assert.deepEqual(said('en', { files: 2, added: 0, removed: 3 }), ['2 files', '2 files changed, lines added: 0, removed: 3'])
})
