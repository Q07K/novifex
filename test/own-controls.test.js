// What an engine draws by itself looks different in each of them, so the app draws it. See ui/Select.vue and style.css.
import assert from 'node:assert/strict'
import { glob, readFile } from 'node:fs/promises'
import { test } from 'node:test'

const all = await Promise.all((await Array.fromAsync(glob('src/**/*.{vue,css}'))).map(async (path) => [path.replaceAll('\\', '/'), await readFile(path, 'utf8')]))
const where = (pattern) => all.filter(([, text]) => pattern.test(text)).map(([path]) => path)

test('no control is left to the engine', () => {
  assert.ok(all.length > 100)
  assert.deepEqual(where(/<select[\s>]/), ['src/ui/Select.vue'])
  assert.deepEqual(where(/accent-color/), [])
  assert.deepEqual(where(/<summary[^>]*>(?!<ChevronRight\b)/), [])
})

test('the room of a scrollbar does not depend on the engine', () => {
  assert.deepEqual(where(/scrollbar-gutter:|scrollbar-color:/), [])
})
