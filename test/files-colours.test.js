import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { COLOURS, colourLines, codeColours, languageOf } from '../src/files/colours.js'

const kindsOf = (lines, text) => lines.flat().filter(([part]) => part.trim() === text).map(([, kind]) => kind)
const joined = (lines) => lines.map((parts) => parts.map(([text]) => text).join(''))

test('the name of a file says its language', () => {
  const names = { 'a.js': 'javascript', 'src/App.vue': 'xml', 'A.TSX': 'typescript', Dockerfile: 'dockerfile', 'x/Makefile': 'makefile', 'Cargo.lock': 'ini', 'run.ps1': 'powershell' }
  for (const [path, language] of Object.entries(names)) assert.equal(languageOf(path), language, path)
  for (const path of ['a.txt', 'LICENSE', '.gitignore', 'a.constructor', 'constructor']) assert.equal(languageOf(path), '', path)
})

test('every line has its own coloured parts, also inside of something that goes over several', async () => {
  const text = "/* one\n two */\nconst a = `x\n${1 + b} y`\n"
  const lines = await colourLines('a.js', text)
  assert.deepEqual(joined(lines), ['/* one', ' two */', 'const a = `x', '${1 + b} y`', ''])
  assert.deepEqual(kindsOf(lines, '/* one'), ['comment'])
  assert.deepEqual(kindsOf(lines, 'two */'), ['comment'])
  assert.deepEqual(kindsOf(lines, 'const'), ['keyword'])
  assert.deepEqual(kindsOf(lines, '`x'), ['string'])
  // What is put into a string is code again.
  assert.deepEqual(kindsOf(lines, '1'), ['number'])
  assert.notEqual(lines[3].find(([part]) => part.includes('b'))[1], 'string')
})

test('no letter is lost or added, whatever is in the file', async () => {
  const some = {
    'a.vue': '<script setup>\nconst a = "<b>&amp;"\n</script>\n\n<style>\n.a { color: red }\n</style>\n',
    'a.html': '<!doctype html>\n<p class="a">한국어 &lt; <img src=x onerror=alert(1)></p>',
    'a.md': '# A\n\n```js\nconst a = 1\n```\n<b>x</b>',
    'a.json': '{ "a": [1, true, null, "x"',
    'a.py': 'def a():\n    """x\n    y"""\n',
  }
  for (const [path, text] of Object.entries(some)) assert.equal(joined(await colourLines(path, text)).join('\n'), text, path)
  const script = await colourLines('a.vue', some['a.vue'])
  assert.deepEqual(kindsOf(script, 'const'), ['keyword'])
})

test('long files and unknown ones have no colours', async () => {
  assert.equal(await colourLines('a.txt', 'const a = 1'), null)
  assert.equal(await colourLines('a.js', 'const a = 1\n'.repeat(10_001)), null)
  assert.equal(await colourLines('a.js', `const a = '${'x'.repeat(512 * 1024)}'`), null)
  assert.equal(await colourLines('a.js', `let a = 1\n${'a'.repeat(5001)}`), null, 'one enormous word would take forever')
})

// The same measure as in tokens.test.js. WCAG 2.2: 4.5 for text (1.4.3).
const light = (hex) => {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const contrast = (a, b) => {
  const [low, high] = [light(a), light(b)].sort((x, y) => x - y)
  return (high + 0.05) / (low + 0.05)
}

test('code can be read in light and dark, also in a chosen line', async () => {
  const { color } = JSON.parse(await readFile(new URL('../design/tokens.json', import.meta.url), 'utf8'))
  for (const [kind, colours] of Object.entries(COLOURS))
    for (const ground of ['canvas', 'surface', 'inset', 'selected'])
      colours.forEach((colour, n) => {
        const ratio = contrast(colour, color[ground][n])
        assert.ok(ratio >= 4.5, `${kind} on ${ground}, ${n ? 'dark' : 'light'}: ${ratio.toFixed(2)}`)
      })
  assert.equal(codeColours['--code-keyword'], `light-dark(${COLOURS.keyword.join(', ')})`)
})
