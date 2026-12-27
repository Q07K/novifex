import assert from 'node:assert/strict'
import { test } from 'node:test'
import { joinLine, joinPairs, readServers, splitLine, splitPairs, tidyName } from '../src/extend/mcp-text.js'

test('a command line is split the way a shell does it', () => {
  assert.deepEqual(splitLine(`  npx -y "a b" --name='c d' C:\\tools\\x.exe "say \\"hi\\"" ""`), ['npx', '-y', 'a b', '--name=c d', 'C:\\tools\\x.exe', 'say "hi"', ''])
  assert.deepEqual(splitLine(' '), [])
  const words = ['C:\\Program Files\\x.exe', '-a', '', 'say "hi"', "it's"]
  assert.deepEqual(splitLine(joinLine(words)), words)
})

test('pairs are read line by line', () => {
  assert.deepEqual(splitPairs('A=1\n\n B = x=y '), { A: '1', B: 'x=y' })
  assert.deepEqual(splitPairs('Authorization: Bearer a:b', ':'), { Authorization: 'Bearer a:b' })
  assert.throws(() => splitPairs('A=1\nnothing'), /nothing/)
  assert.equal(joinPairs({ A: '1' }), 'A=1')
  assert.equal(joinPairs({ A: '1' }, ':'), 'A: 1')
})

test('reads the JSON of a README in every usual shape', () => {
  const server = { command: 'npx', args: ['-y', 'x', 3], env: { PORT: 80 } }
  const wanted = { servers: [{ name: 'my-files', command: 'npx', args: ['-y', 'x', '3'], env: { PORT: '80' } }], skipped: [] }
  const inside = JSON.stringify({ 'my files': server })
  for (const text of [`{"mcpServers": ${inside}}`, `{"servers": ${inside}}`, inside, `"mcpServers": ${inside}`, inside.slice(1, -1), `\`\`\`json\n${inside}\n\`\`\``]) {
    assert.deepEqual(readServers(text), wanted, text)
  }
  assert.deepEqual(readServers('{"a": {"url": "https://example.com/mcp", // here\n "headers": {"K": "v,}"},}}').servers, [{ name: 'a', url: 'https://example.com/mcp', headers: { K: 'v,}' } }])
  assert.deepEqual(readServers('{"command": "x"}').servers[0], { name: '', command: 'x', args: [], env: {} })
  assert.deepEqual(readServers('{"a": {"type": "sse", "url": "https://example.com"}}'), { servers: [], skipped: ['a'] })
  assert.throws(() => readServers('hello'), /json/)
  assert.throws(() => readServers('{"a": 1}'), /none/)
  assert.equal(tidyName(' ../내 서버! '), '내-서버')
})
