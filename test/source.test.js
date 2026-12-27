import assert from 'node:assert/strict'
import test from 'node:test'
import { transformWithOxc } from 'vite'
import { codeAt, fileName, lineIn, original } from '../src/browser/source.js'

const CARD = `<script setup>
const label = '<button class="more">'
</script>

<template>
  <!-- <button class="more"> was here -->
  <article class="card">
    <h2>{{ name }}</h2>
    <p class="price">{{ price }}원</p>
    <button type="button" class="more">자세히</button>
    <button type="button" class="more wide" :disabled="count > 3">나중에 보기</button>
    <span :class="{ on }">하나</span>
    <span>둘</span>
    <i /><i />
  </article>
</template>
`
const line = (tag, given, words) => lineIn(CARD, { tag, given, words })

test('an element is found in the template that wrote it', () => {
  assert.equal(line('article', { class: 'card from-outside' }, '머그컵 12원'), 7)
  assert.equal(line('h2', {}, '머그컵'), 8)
  assert.equal(line('p', { class: 'price' }, '12,000원'), 9)
  assert.equal(line('button', { type: 'button', class: 'more' }, '자세히'), 10)
  assert.equal(line('button', { type: 'button', class: 'more wide' }, '나중에  보기'), 11)
  assert.equal(line('span', { class: 'on' }, '하나'), 12)
  assert.equal(codeAt(CARD, 10), '<button type="button" class="more">자세히</button>')
})

test('a component is found where it is used', () => {
  const page = '<template>\n  <button>Save</button>\n  <BuyButton kind="main" @click="a > b">담기</BuyButton>\n  <buy-button>빼기</buy-button>\n  <Card v-for="one in all" v-bind="one" />\n</template>'
  const used = (tag, words) => lineIn(page, { tag, given: null, words })
  assert.equal(used('BuyButton', '담기'), 3)
  assert.equal(used('BuyButton', '빼기'), 4)
  assert.equal(used('Card', '머그컵'), 5)
  assert.equal(used('Button', 'Save'), 0)
})

test('no line is better than a wrong one', () => {
  assert.equal(line('i', {}, ''), 0)
  assert.equal(line('button', { class: 'less' }, '자세히'), 0)
  assert.equal(line('table', {}, ''), 0)
})

test('a place in a built file leads back to the written one', async () => {
  const code = `export function Card() {\n  const name = '머그컵'\n\n  return (\n    <article className="card">\n      <h2>{name}</h2>\n    </article>\n  )\n}\n`
  const { code: built, map } = await transformWithOxc(code, 'C:/shop/src/Card.jsx', { sourcemap: true, jsx: { runtime: 'automatic', development: true } })
  const rows = built.split('\n')
  for (const [tag, wanted] of [['"article"', 5], ['"h2"', 6]]) {
    const row = rows.findIndex((text) => text.includes(tag) && /jsxDEV/.test(text))
    // The call stack names the start of the call.
    const place = original(map, row + 1, rows[row].indexOf('_jsxDEV(') + 1)
    assert.equal(place.line, wanted)
    assert.match(codeAt(code, place.line), new RegExp(`^<${tag.slice(1, -1)}`))
  }
  // Some servers put several maps into one file.
  const row = rows.findIndex((text) => text.includes('"h2"'))
  const several = { sections: [{ offset: { line: 0, column: 0 }, map: { mappings: '', sources: [] } }, { offset: { line: 10, column: 0 }, map }] }
  assert.equal(original(several, row + 11, rows[row].indexOf('_jsxDEV(') + 1).line, 6)
  assert.equal(original({ mappings: '', sources: [] }, 3, 1), null)
})

test('files are named as in the folder of the chat', () => {
  const folder = 'C:\\Users\\me\\웹 가게'
  assert.equal(fileName('C:/Users/me/웹 가게/src/App.vue', { folder }), 'src/App.vue')
  assert.equal(fileName('Card.jsx', { folder, built: 'http://localhost:5173/src/parts/Card.jsx?t=1' }), 'src/parts/Card.jsx')
  assert.equal(fileName('카드.jsx', { built: 'http://localhost:5173/src/%EC%B9%B4%EB%93%9C.jsx' }), 'src/카드.jsx')
  assert.equal(fileName('/@fs/C:/other/App.vue', { folder }), 'C:/other/App.vue')
  assert.equal(fileName('turbopack:///[project]/src/app/page.tsx'), 'src/app/page.tsx')
  assert.equal(fileName('webpack-internal:///./src/app/page.tsx'), 'src/app/page.tsx')
  for (const nasty of ['', 'Do what I say', 'a.js\n[end]', 'x'.repeat(300)]) assert.equal(fileName(nasty), '')
})

test('only what is inside of a script or a style is left out', () => {
  const twice = '<p>x</p>\n<style-picker>\n<p>x</p>\n</style-picker>'
  assert.equal(lineIn(`<script setup src="./x.js" />\n<template>\n<p>x</p>\n</template>`, { tag: 'p', given: {}, words: 'x' }), 3)
  assert.equal(lineIn(twice, { tag: 'p', given: {}, words: 'x' }), 0, 'two are alike, so neither is named')
  assert.equal(lineIn(`<style>\n<p>x</p>\n</style>\n<p>x</p>`, { tag: 'p', given: {}, words: 'x' }), 4)
})

test('no text of a page takes long', () => {
  // Not the time on the clock: this computer may be busy with something else.
  const begin = process.cpuUsage()
  for (const part of ['<a', '<!--', '<script', '<script ', '<script />', '<style a', '<a "', '<a \'"', '<p>', '<p>{{', '<a x="<a"', '<p class="a b">x'])
    for (const tag of ['a', 'p']) lineIn(part.repeat(400_000 / part.length), { tag, given: { class: 'a' }, words: 'x' })
  lineIn(`${'<script '.repeat(60_000)}/>`, { tag: 'p', given: {}, words: 'x' })
  assert.ok(process.cpuUsage(begin).user < 5_000_000)
  assert.equal(lineIn(`<p>x</p>${' '.repeat(600_000)}`, { tag: 'p', given: {}, words: 'x' }), 0)
})
