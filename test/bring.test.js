import assert from 'node:assert/strict'
import { test } from 'node:test'
import { bring, follow, pageOf } from '../src/design/bring.js'

const files = {
  'site/css/a.css': '@import "names.css";\n@import url(print.css) print;\nbody { background: url(../img/b.png); color: var(--a) } i::after { content: "</style>" }',
  'site/css/names.css': ':root { --a: 주황 }',
  'site/css/print.css': 'p { color: black }',
  'site/img/b.png': 'PNG',
  'site/app.js': 'const a = "</script>"',
  'site/main.js': "import { a } from './a.js'",
}
const asked = []
const read = async (path) => {
  asked.push(path)
  if (!(path in files)) throw Error('no')
  return Buffer.from(files[path]).toString('base64')
}

test('follows links only inside the folder', () => {
  const from = 'site/index.html'
  assert.deepEqual(['a.css', './css/a.css?v=2#x', '../b.css', '/c.css', 'my%20file.css', '100%.css'].map((link) => follow(from, link)), ['site/a.css', 'site/css/a.css', 'b.css', 'c.css', 'site/my file.css', 'site/100%.css'])
  // A name can have any sign in it but a slash.
  assert.equal(follow(from, 'c%23%20notes.md#top'), 'site/c# notes.md')
  for (const wrong of ['a%2Fb.css', '../../x.css', 'https://example.com/a.css', '//example.com/a.css', 'data:text/css,x', 'C:/x.css', '..\\..\\x.css', 'file:///x', '#a', '', '%2e%2e/%2e%2e/x.css']) assert.equal(follow(from, wrong), null, wrong)
})

test('a link leads to a page of the folder or nowhere', () => {
  const from = 'site/index.html'
  const pages = { 'about.html': 'site/about.html', '../a.svg?v=1': 'a.svg', '/': 'index.html', './': 'site/index.html', '.': 'site/index.html', '..': 'index.html', 'docs/?q#b': 'site/docs/index.html', '/docs/B.HTM': 'docs/B.HTM' }
  for (const [link, path] of Object.entries(pages)) assert.equal(pageOf(from, link)?.path, path, link)
  assert.deepEqual(pageOf(from, 'about.html?x=1#team'), { path: 'site/about.html', id: 'team' })
  for (const wrong of ['../../', '../../x.html', 'https://example.com/a.html', '//example.com/a.html', 'file:///c:/a.html', 'C:/a.html', 'a.css', '.env', 'docs', '?q', '', 'mailto:a@example.com']) assert.equal(pageOf(from, wrong), null, wrong)
})

test('puts styles, pictures and plain scripts into the page', async () => {
  const page = `<!doctype html><head><link rel="stylesheet" href="css/a.css" data-nx="2"><link rel=icon href=x.ico>
<link rel="stylesheet" href="https://example.com/far.css"><style>b { background: url('img/b.png') }</style></head>
<body><img data-nx="5" alt="b" src="img/b.png"><img src="none.png"><img src="data:image/gif;base64,AA==">
<script src="app.js" defer></script><script type="module" src="main.js"></script><script>const inline = 1</script></body>`
  const { page: out, missing } = await bring(page, 'site/index.html', read)
  assert.ok(out.includes(':root { --a: 주황 }') && out.includes('@media print {p { color: black }}'))
  assert.equal(out.match(/data:image\/png;base64,UE5H/g).length, 3)
  assert.ok(out.includes('content: "<\\/style>"') && out.endsWith('</body><script>const a = "<\\/script>"</script>'))
  assert.ok(out.includes('<img data-nx="5" alt="b" src="data:image/png;base64,UE5H">'))
  assert.ok(out.includes('<link rel=icon href=x.ico>') && out.includes('const inline = 1'))
  assert.deepEqual(missing.sort(), ['https://example.com/far.css', 'site/main.js', 'site/none.png'])
  assert.equal(new Set(asked).size, asked.length, 'every file is read once')
})

test('a page gets no file of another kind', async () => {
  const read = async (path) => assert.fail(path)
  const page = '<link rel=stylesheet href=".env"><script src="keys.json"></script><img src="notes.md"><style>@import "secret.txt"; a { background: url(.git/config) }</style><script src=".env#a.js"></script>'
  const { page: out, missing } = await bring(page, 'index.html', read)
  assert.ok(out.startsWith('<link rel=stylesheet href=".env"><script src="keys.json"></script>'))
  assert.equal(missing.length, 6)
})

test('a page can only bring so much', async () => {
  const pictures = Array.from({ length: 100 }, (_, n) => `<img src="${n}.png">`).join('')
  const { missing } = await bring(pictures, 'index.html', async () => 'QUJD')
  assert.equal(missing.length, 40)
  const large = await bring(pictures, 'index.html', async () => 'A'.repeat(8_000_000))
  assert.equal(large.missing.length, 98)
})

test('a circle of styles ends', async () => {
  files['c.css'] = '@import "c.css"; p { color: red }'
  const { page } = await bring('<link rel=stylesheet href=c.css>', 'index.html', read)
  assert.ok(page.includes('p { color: red }'))
})
