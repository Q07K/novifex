import assert from 'node:assert/strict'
import test from 'node:test'
import { asText, byDay, guess, jobs, models, points, sideBySide, unchecked } from '../src/models/evaluate-results.js'

const run = (model, task, passed, more = {}) => ({
  at: Date.UTC(2026, 0, 5, 12), engine: '1', server: 'http://a/v1', model, window: 32768, task, passed, checks: 4, finished: true,
  seconds: 60, requests: 2, calls: 5, failed_calls: 0, first_word: 1, speed: 20, ...more,
})

test('every task counts the same, however often it ran', () => {
  assert.equal(points([run('a', 'x', 4), run('a', 'x', 4), run('a', 'x', 4), run('a', 'y', 0)]), 50)
  assert.equal(points([run('a', 'x', 0), run('a', 'x', 4)]), 50)
  assert.equal(points([]), 0)
})

test('sums up each model, the best first, and keeps windows apart', () => {
  const list = models([
    run('small', 'x', 1, { finished: false, failed_calls: 2, speed: null }),
    run('large', 'x', 4, { speed: 10 }),
    run('large', 'x', 2, { speed: 30, seconds: 120 }),
    run('large', 'y', 4, { speed: 20 }),
    run('large', 'x', 1, { window: 8192 }),
  ])
  assert.deepEqual(list.map((m) => [m.model, m.window, Math.round(m.points)]), [['large', 32768, 88], ['small', 32768, 25], ['large', 8192, 25]])
  const [large, small] = list
  assert.deepEqual([large.often, large.speed, large.seconds, large.calls], [[1, 2], 20, 75, 15])
  assert.deepEqual([small.speed, small.finished, small.failed], [null, 0, 2])
})

test('keeps two settings of one model apart, but not two versions of the server', () => {
  const about = (more) => ({ about: { kind: 'llama.cpp', version: 'b1', quant: 'Q4_K_M', window_from: 'server', ...more } })
  const list = models([
    run('a', 'x', 1),
    run('a', 'x', 2, about({ quant: 'Q8_0' })),
    run('a', 'x', 4, about()),
    run('a', 'x', 4, about({ version: 'b2' })),
  ])
  assert.deepEqual(list.map((m) => [m.about?.quant, m.records.length, m.programs]), [
    ['Q4_K_M', 2, ['llama.cpp b2', 'llama.cpp b1']],
    ['Q8_0', 1, ['llama.cpp b1']],
    [undefined, 1, []],
  ])
})

test('keeps runs with other settings of the server apart, and one easy task does not lead', () => {
  const list = models([
    run('a', 'x', 4, { asked: { temperature: 0.7 } }),
    run('a', 'x', 2),
    run('a', 'y', 2),
    run('a', 'x', 2, { asked: { extra: { top_k: 1 } } }),
  ])
  assert.deepEqual(list.map((m) => [m.asked, m.records.length, m.points]), [[undefined, 2, 50], [{ temperature: 0.7 }, 1, 100], [{ extra: { top_k: 1 } }, 1, 50]])
})

test('a finished job that nobody checked is not called good', () => {
  const worked = { finished: 5, passed: 2, refuted: 1, stopped: 1, failed: 1, open: 1 }
  assert.deepEqual([jobs(worked), unchecked(worked)], [8, 2])
})

test('compares models only over what all of them have done', () => {
  const both = sideBySide(models([run('a', 'x', 4), run('a', 'y', 0), run('b', 'x', 2)]))
  assert.deepEqual(both, { common: ['x'], points: [100, 50] })
  assert.deepEqual(sideBySide(models([run('a', 'x', 4), run('b', 'y', 2)])).common, [])
})

test('shows one entry for each day', () => {
  const later = { at: Date.UTC(2026, 0, 9, 12), engine: '2' }
  const days = byDay([run('a', 'x', 2), run('a', 'x', 4, later), run('a', 'y', 4, later)])
  assert.deepEqual(days.map((d) => [d.points, d.runs, d.tasks, d.engine]), [[100, 2, 2, '2'], [50, 1, 1, '1']])
})

test('guesses the time from earlier runs of the same model', () => {
  const tasks = [{ id: 'x', minutes: 1 }, { id: 'y', minutes: 3 }]
  const at = { server: 'http://a/v1', model: 'a' }
  assert.deepEqual(guess(tasks, ['x', 'y'], 2, at, [run('b', 'x', 4)]), { seconds: 480, known: false })
  assert.deepEqual(guess(tasks, ['x', 'y'], 2, at, [run('a', 'x', 4, { seconds: 30 })]), { seconds: 240, known: true })
})

test('a copied table stays a table', () => {
  assert.equal(asText(['a', 'b'], [['x|y', 1]]), '| a | b |\n| --- | --- |\n| x\\|y | 1 |')
})
