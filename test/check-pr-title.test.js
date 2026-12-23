import assert from 'node:assert/strict'
import { test } from 'node:test'
import { titleProblem } from '../scripts/check-pr-title.mjs'

test('accepts conventional titles', () => {
  for (const title of ['feat: add model picker', 'fix(models)!: drop the old setting', 'build(deps-dev): bump electron from 1.0.0 to 1.0.1']) {
    assert.equal(titleProblem(title), null, title)
  }
})

test('rejects titles that would make a poor commit subject', () => {
  for (const title of ['', 'update stuff', 'feature: add x', 'fix:no space', 'fix: ends with a stop.', `fix: ${'x'.repeat(80)}`]) {
    assert.notEqual(titleProblem(title), null, title)
  }
})

test('only Dependabot may use a long title', () => {
  const title = 'build(deps-dev): bump electron-builder from 26.18.0 to 26.18.1 in the npm group'
  assert.equal(titleProblem(title, 'dependabot[bot]'), null)
  assert.notEqual(titleProblem(title, 'someone'), null)
  assert.notEqual(titleProblem('Bump things', 'dependabot[bot]'), null)
})
