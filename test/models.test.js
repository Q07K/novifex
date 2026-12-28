import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { place, repair } from '../src/models/address.js'
import { failedOf, FIXES, parts, say, TEXTS, worst } from '../src/models/findings.js'
import { noteName, notesForModel, readExtra, startsAt, tokens, usedWindow, windowFits } from '../src/models/values.js'

test('addresses are repaired', () => {
  const first = (typed) => repair(typed)[0]
  assert.equal(first('192.168.0.5:8000'), 'http://192.168.0.5:8000/v1')
  assert.equal(first('my model server'), undefined)
  assert.equal(first(' http://192.168.0.5:8000/v1/ '), 'http://192.168.0.5:8000/v1')
  assert.equal(first('http://0.0.0.0:8080'), 'http://127.0.0.1:8080/v1')
  assert.equal(first('http://gpu:8000/v1/chat/completions'), 'http://gpu:8000/v1')
  assert.equal(first('models.example.com'), 'https://models.example.com/v1')
  assert.deepEqual(repair('localhost:11434'), ['http://127.0.0.1:11434/v1', 'http://localhost:11434/v1'])
  assert.deepEqual(repair('https://example.com/api/v3'), ['https://example.com/api/v3'])
  assert.deepEqual(repair('https://example.com/api'), ['https://example.com/api', 'https://example.com/api/v1'])
  assert.deepEqual(repair('http://[::1]:8000'), ['http://[::1]:8000/v1'])
  for (const bad of ['', '  ', 'ftp://a', 'http://', 'http://me:pw@a/v1', 'a b']) assert.deepEqual(repair(bad), [], bad)
})

test('only addresses that surely stay close are called close', () => {
  const at = (host) => place(`http://${host}/v1`)
  for (const host of ['localhost:1', '127.0.0.1', '[::1]:8000']) assert.equal(at(host), 'here', host)
  for (const host of ['10.0.0.2', '192.168.1.9:80', '172.31.0.1', 'gpu:8000', 'gpu.local', '[fd00::1]']) assert.equal(at(host), 'near', host)
  for (const host of ['10.example.com', '172.32.0.1', '8.8.8.8', 'api.example.com', 'local.example.com', '[2001:db8::1]', 'fd.example.com']) assert.equal(at(host), 'away', host)
})

test('every finding of the engine has Korean words with the same values', async () => {
  const rust = await readFile(new URL('../src-tauri/engine/src/check.rs', import.meta.url), 'utf8')
  const ids = new Set(rust.match(/"(?:reach|answer|tools|result|cache|speed|window|memory|many)\.[a-z]+"/g).map((id) => id.slice(1, -1)))
  assert.deepEqual([...ids].sort(), Object.keys(TEXTS).sort())
  const fixes = [...rust.split('const FIXES')[1].split('\n];')[0].matchAll(/\(\s*"(\w+)",\s*"((?:[^"\\]|\\.)*)"/g)]
  assert.deepEqual(fixes.map(([, name]) => name).sort(), Object.keys(FIXES).sort())
  // Commands must not get lost in the translation.
  const codes = (text) => text.replaceAll('\\"', '"').split('`').filter((_, n) => n % 2).sort()
  for (const [, name, text] of fixes) assert.deepEqual(new Set(codes(FIXES[name])), new Set(codes(text)), name)
})

test('a finding is said in the language of the person', () => {
  const finding = { id: 'window.small', level: 'warning', title: 'Window', text: 'English', fix: 'Do it', values: { window: '{used}', fix: 'llama_window' } }
  assert.equal(say(finding, 'en').text, 'English')
  assert.match(say(finding, 'ko').text, /한 번에 \{used\}토큰/)
  assert.deepEqual(parts(say(finding, 'ko').fix)[1], { code: '-c 32768' })
  assert.equal(say({ ...finding, id: 'new.one' }, 'ko').text, 'English')
  const parser = { id: 'tools.vllm', level: 'bad', title: 'Tools', text: 'English', values: { parser: 'qwen3_xml', fix: 'vllm_parser' } }
  assert.deepEqual(parts(say(parser, 'ko').fix)[1], { code: '--enable-auto-tool-choice --tool-call-parser qwen3_xml' })
  assert.equal(worst([{ level: 'good' }, { level: 'bad' }, { level: 'warning' }]), 'bad')
  assert.equal(worst([]), 'good')
})

test('shows what the engine makes of the values', () => {
  assert.deepEqual([usedWindow(65536, 32768), usedWindow(null, 262144), usedWindow(200000, 262144), usedWindow(null, null)], [32768, 262144, 200000, 8192])
  assert.deepEqual(['', 4096, 20000, 4095, 0, 8192.5, '8k', 5e9].map(windowFits), [true, true, true, false, false, false, false, false])
  assert.equal(tokens('abcd한글'), 3)
  assert.equal(noteName(' Build: how '), 'build--how')
  assert.equal(noteName('../../한글 메모'), '한글-메모')
  assert.equal(notesForModel([{ name: 'a', text: 'x' }]).fits, true)
  const long = notesForModel([{ name: 'a', text: 'word '.repeat(9000) }])
  assert.equal(long.fits, false)
  // Only what is sent costs something.
  assert.ok(long.tokens <= 1001)
})

test('extra fields cannot replace what the app sends', () => {
  assert.deepEqual(readExtra(' '), { value: null })
  assert.deepEqual(readExtra('{"seed": 1}'), { value: { seed: 1 } })
  assert.equal(readExtra('{seed: 1}').error, 'json')
  assert.equal(readExtra('[1]').error, 'object')
  assert.deepEqual(readExtra('{"messages": []}'), { error: 'own', name: 'messages' })
})

test('a check marks only the model it was for', () => {
  const check = (more) => ({ model: 'a', findings: [{ level: 'bad' }], stopped: false, error: '', ...more })
  assert.equal(failedOf(check(), 'a'), 'a')
  assert.equal(failedOf(check({ findings: [], error: 'gone' }), 'a'), 'a')
  assert.equal(failedOf(check({ findings: [{ level: 'good' }] }), 'a', 'a'), undefined)
  // Another model was chosen afterwards, or the check was not finished: what was known stays.
  assert.equal(failedOf(check(), 'b'), undefined)
  assert.equal(failedOf(check(), 'b', 'b'), 'b')
  assert.equal(failedOf(check({ stopped: true }), 'a', 'a'), 'a')
  assert.equal(failedOf(undefined, 'a'), undefined)
})

// The same numbers are in settings.rs.
test('chats are shortened from the size that the engine takes', () => {
  assert.deepEqual(startsAt(32768), { clears: 18576, sums: 21795 })
  assert.deepEqual(startsAt(1048576, ''), { clears: 780432, sums: 915706 })
  assert.deepEqual(startsAt(1048576, 131072), { clears: 92304, sums: 108303 })
  assert.deepEqual(startsAt(200000, 400000), { clears: 144000, sums: 168960 })
  assert.deepEqual(startsAt(1048576, 400000), { clears: 294000, sums: 344960 })
})
