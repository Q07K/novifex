import assert from 'node:assert/strict'
import { test } from 'node:test'
import { counter, heard } from '../src/design/heard.js'
import { change, lineOf, tags, withMarks, wordsOf } from '../src/design/source.js'

const page = `<!doctype html>
<!-- <b>no</b> -->
<html lang="ko">
<head><title>a < b</title><style>a > b { color: red } /* <i> */</style></head>
<body>
<h1 class="big" title="1 > 2">Tom &amp; Ann</h1>
<p>Some <b>bold</b> words</p>
<br><img src="x" alt=">" /><button style='color: red; background: url("a;b")' disabled>Send</button>
<script>if (a < b) document.write('<em>x</em>')</script>
<svg><path d="M0 0"/></svg>
</body></html>`

const names = tags(page).filter((t) => !t.closes).map((t) => t.name)
const at = (name) => names.indexOf(name)

test('finds the tags a browser would find', () => {
  assert.deepEqual(names, ['html', 'head', 'title', 'style', 'body', 'h1', 'p', 'b', 'br', 'img', 'button', 'script', 'svg', 'path'])
  const marked = withMarks(page)
  assert.ok(marked.includes(`<h1 data-nx="${at('h1')}" class="big" title="1 > 2">`))
  assert.ok(marked.includes('/* <i> */') && marked.includes("'<em>x</em>'") && marked.includes('<!-- <b>no</b> -->'))
  assert.equal(marked.replace(/ data-nx="\d+"/g, ''), page)
  assert.equal(lineOf(page, at('h1')), 6)
  assert.equal(lineOf(page, 99), 0)
  for (const odd of ['', '<', '<a', '<style>', '<p class="', '<script>x']) assert.equal(withMarks(odd).replace(/ data-nx="\d+"/g, ''), odd)
})

test('reads a page that a model never finished without a pause', () => {
  const start = performance.now()
  for (const part of ['<div>', '<a b="', '<', '<link ', '<style>', '<title>x</title>', '<!--', "<a b='<a b=\"", '</', '<!', '<a =']) tags(part.repeat(50000))
  assert.ok(performance.now() - start < 3000)
  assert.deepEqual(tags(`<p title=it's>a</p><a b="<i>`).map((t) => t.name), ['p', 'p'])
})

test('changes words only where nothing else is inside', () => {
  assert.equal(wordsOf(page, at('h1')), 'Tom & Ann')
  assert.equal(wordsOf(page, at('p')), null)
  assert.equal(wordsOf(page, at('img')), null)
  assert.equal(wordsOf(page, -1), null)
  const changed = change(page, at('h1'), { words: '<script>alert(1)</script> & more' })
  assert.ok(changed.includes('title="1 > 2">&lt;script&gt;alert(1)&lt;/script&gt; &amp; more</h1>'))
  assert.equal(change(page, at('p'), { words: 'gone' }), page)
})

test('puts styles into the tag and keeps the others', () => {
  const button = change(page, at('button'), { styles: { color: '#123456', padding: '8px' } })
  assert.ok(button.includes('<button style="background: url(&quot;a;b&quot;); color: #123456; padding: 8px" disabled>'), button)
  assert.ok(change(page, at('path'), { styles: { color: 'red' } }).includes('<path d="M0 0" style="color: red"/>'))
  assert.ok(change(page, at('img'), { styles: { width: '4px' } }).includes('alt=">" style="width: 4px" />'))
  assert.ok(change(page, at('b'), { words: 'fat', styles: { color: 'red' } }).includes('<b style="color: red">fat</b>'))
  // An empty value takes the style away, and no value can leave its place.
  assert.ok(change(page, at('button'), { styles: { color: '', background: '' } }).includes('<button disabled>'))
  const nasty = change(page, at('h1'), { styles: { color: 'red"><script>x</script>;position:fixed' } })
  assert.ok(nasty.includes('style="color: redscriptx/scriptposition:fixed"'), nasty)
  assert.equal(change(page, 99, { styles: { color: 'red' } }), page)
})

test('lets only known messages of a page through', () => {
  for (const wrong of [null, 1, 'x', {}, { picked: 'x' }, { ready: true }, { page: 'x' }, { drawn: 'x' }]) assert.equal(heard(wrong), null)
  const [element, ...rest] = heard({ picked: [{ mark: 2, selector: 'main > p', text: 'x\n\n y', styles: { color: 'red', evil: 'x' }, box: { width: 1.4, height: 'x' } }, null, 3] }).picked
  assert.equal(rest.length, 0)
  assert.equal(element.selector, 'main > p')
  assert.equal(heard({ picked: [{ selector: 'a'.repeat(900) }] }).picked[0].selector, '', 'a part of one is none')
  assert.deepEqual([element.mark, element.text, element.styles, element.box], [2, 'x y', { color: 'red' }, { x: 0, y: 0, width: 1, height: 0 }])
  assert.equal(heard({ picked: Array(50).fill({}) }).picked.length, 6)
  assert.deepEqual(heard({ tall: 120.4 }), { tall: 120 })
  assert.equal(heard({ tall: '120px' }), null)
  assert.equal(heard({ picked: [], lost: 'x' }).lost, undefined)
  assert.equal(heard({ picked: [], lost: 1 }).lost, 1)
  assert.equal(heard({ note: 'closed', text: 'x' }), null, 'only a text that we have')
  const pin = { id: 'x'.repeat(90), at: { x: 7, y: 'x' }, box: { x: 1.2, evil: 1 }, gone: 'x' }
  const clean = { id: 'x'.repeat(40), at: { x: 1, y: 0 }, box: { x: 1, y: 0, width: 0, height: 0 }, gone: false, mark: -1 }
  assert.deepEqual(heard({ picked: [], at: { x: 0.5, y: -1 }, over: 'x', pin }), { picked: [], over: 0, at: { x: 0.5, y: 0 }, pin: clean })
  assert.deepEqual(heard({ boxes: [null, ...Array(50).fill({ x: 1 })], pin: { id: 1 } }), { boxes: [clean.box, ...Array(5).fill(clean.box)].map((box, n) => ({ ...box, x: n ? 1 : 0 })), pin: null })
  assert.deepEqual(heard({ note: 'asks', text: `Really\ndelete?${' '.repeat(900)}` }), { note: 'asks', text: 'Really delete?' })
  assert.deepEqual(heard({ link: ` https://example.com/${'a'.repeat(900)}` }).link.length, 300)
})

test('a page may send so many messages in a second and no more', () => {
  const full = counter()
  const send = (times, at) => Array.from({ length: times }, () => full(at)).filter(Boolean).length
  assert.equal(send(144, 10) + send(144, 900), 0, 'two for each picture of a fast screen')
  assert.equal(send(300, 1100), 0, 'a new second')
  assert.equal(send(5, 2000), 5)
  assert.equal(send(5, 2100), 0)
})
