import assert from 'node:assert/strict'
import { test } from 'node:test'
import { asRange, findIn, findLines, linesOf, widest, withMarks } from '../src/files/lines.js'
import { above, fullPath, moveTo, rowsOf, toAsk } from '../src/files/tree.js'
import { kindOf, sizeOfSvg, sizeText, timeText } from '../src/files/kinds.js'

const entry = (name, more) => ({ name, folder: !name.includes('.'), size: 1, changed: 1, ignored: false, ...more })
const listing = (path, names, more) => ({ path, entries: names.map((one) => (typeof one === 'string' ? entry(one) : one)), more: false, why: '', ...more })
const all = (...some) => Object.fromEntries(some.map((one) => [one.path, one]))
const short = (rows) => rows.map(({ path, level, note }) => `${'  '.repeat(level - 1)}${note ? `(${note})` : path}`)

test('open folders show what is in them, level by level', () => {
  const listings = all(listing('', ['docs', 'src', 'a.js']), listing('src', ['deep', 'b.js']), listing('src/deep', []))
  assert.deepEqual(short(rowsOf({ listings, open: ['src'] })), ['docs', 'src', '  src/deep', '  src/b.js', 'a.js'])
  const rows = rowsOf({ listings, open: ['src', 'src/deep', 'docs'] })
  assert.deepEqual(short(rows), ['docs', '  (loading)', 'src', '  src/deep', '    (empty)', '  src/b.js', 'a.js'])
  assert.deepEqual(rows.filter(({ level, note }) => level === 1 && !note).map(({ place, of }) => [place, of]), [[1, 3], [2, 3], [3, 3]])
})

test('a folder says why it cannot be read, and that there is more in it', () => {
  const listings = all(listing('', ['src']), listing('src', ['a.js'], { more: true }))
  assert.deepEqual(short(rowsOf({ listings, open: ['src'] })), ['src', '  src/a.js', '  (more)'])
  listings.src = listing('src', [], { why: 'No.' })
  const [, row] = rowsOf({ listings, open: ['src'] })
  assert.deepEqual([row.note, row.why], ['why', 'No.'])
})

test('what is in an ignored or a new folder is that, too', () => {
  const listings = all(listing('', [entry('dist', { ignored: true }), 'fresh']), listing('dist', ['js']), listing('dist/js', ['a.js']), listing('fresh', ['b.js']))
  const rows = rowsOf({ listings, open: ['dist', 'dist/js', 'fresh'], marks: { fresh: 'new' } })
  assert.deepEqual(rows.filter((row) => row.ignored).map(({ path }) => path), ['dist', 'dist/js', 'dist/js/a.js'])
  assert.deepEqual(rows.filter((row) => row.mark).map(({ path, mark }) => [path, mark]), [['fresh', 'new'], ['fresh/b.js', 'new']])
})

test('a changed file marks its folders, and a removed one has a row of its own', () => {
  const listings = all(listing('', ['src', 'a.js']), listing('src', ['deep', 'A.js', 'c.js']))
  const rows = rowsOf({ listings, open: ['src'], marks: { 'src/deep/x.js': 'changed', 'src/B.js': 'removed', 'gone/y.js': 'removed' } })
  assert.deepEqual(short(rows), ['src', '  src/deep', '  src/A.js', '  src/B.js', '  src/c.js', 'a.js'])
  assert.deepEqual(rows.filter(({ dot }) => dot).map(({ path }) => path), ['src', 'src/deep'])
  assert.deepEqual(rows.filter(({ gone }) => gone).map(({ path, mark }) => [path, mark]), [['src/B.js', 'removed']])
})

test('only folders that can be seen are asked for', () => {
  assert.deepEqual(toAsk(['src', 'src/deep', 'docs/old', 'src/deep/er']), ['', 'src', 'src/deep', 'src/deep/er'])
  assert.deepEqual(above('src/deep/a.js'), ['src', 'src/deep'])
  assert.deepEqual(above('a.js'), [])
})

test('the keys go through the tree as in a file manager', () => {
  const listings = all(listing('', ['docs', 'src', 'a.js']), listing('src', ['deep', 'b.js']))
  const rows = rowsOf({ listings, open: ['src'] })
  const names = (n) => rows[n]?.path
  // docs, src, src/deep, src/b.js, a.js
  assert.deepEqual(moveTo(rows, 1, 'ArrowRight'), { go: 2 })
  assert.deepEqual(moveTo(rows, 0, 'ArrowRight'), { fold: 'docs' })
  assert.deepEqual(moveTo(rows, 1, 'ArrowLeft'), { fold: 'src' })
  assert.deepEqual(moveTo(rows, 3, 'ArrowLeft'), { go: 1 })
  assert.equal(moveTo(rows, 0, 'ArrowLeft'), null)
  assert.equal(moveTo(rows, 3, 'ArrowRight'), null)
  assert.deepEqual(moveTo(rows, 0, 'ArrowUp'), { go: 0 })
  assert.deepEqual(moveTo(rows, 4, 'ArrowDown'), { go: 4 })
  assert.deepEqual(moveTo(rows, 1, 'End'), { go: 4 })
  assert.deepEqual(moveTo(rows, 1, 'PageDown', 2), { go: 3 })
  assert.equal(names(moveTo(rows, 0, 'b').go), 'src/b.js')
  assert.equal(moveTo(rows, 0, 'z'), null)
  assert.deepEqual(moveTo(rows, -1, 'ArrowDown'), { go: 0 })
})

test('a path on this computer is written like its folder', () => {
  assert.equal(fullPath('C:\\work\\', 'src/a.js'), 'C:\\work\\src\\a.js')
  assert.equal(fullPath('C:/work', 'src/a.js'), 'C:/work/src/a.js')
  assert.equal(fullPath('C:\\work', ''), 'C:\\work')
})

test('lines are counted as the engine counts them', () => {
  assert.deepEqual(linesOf('a\r\nb\n\nc'), ['a', 'b', '', 'c'])
  assert.deepEqual(linesOf('a\n'), ['a'])
  assert.deepEqual(linesOf('\n'), [''])
  assert.deepEqual(linesOf(''), [])
})

test('some lines are named by the first and the last', () => {
  assert.equal(asRange('src/a.js', 12, 18), 'src/a.js:12-18')
  assert.equal(asRange('src/a.js', 12, 12), 'src/a.js:12')
})

test('a comment finds its lines after others came before them, and says when they are gone', () => {
  const place = { first: 2, last: 3, head: 'b', tail: 'c' }
  assert.equal(findLines(['a', 'b', 'c'], place), 2)
  assert.equal(findLines(['x', 'y', 'a', 'b', 'c', 'q', 'b', 'c'], place), 4)
  assert.equal(findLines(['a', 'b', 'x', 'c'], place), 0)
  assert.equal(findLines([], place), 0)
})

test('words are found without regard to large and small letters, and are only words', () => {
  assert.deepEqual(findIn(['Cup and cup', 'x', '컵 a.c'], 'cup'), [{ line: 1, from: 0, to: 3 }, { line: 1, from: 8, to: 11 }])
  assert.deepEqual(findIn(['abc', 'a.c'], 'a.c'), [{ line: 2, from: 0, to: 3 }])
  assert.deepEqual(findIn(['abc'], ''), [])
  assert.equal(findIn(Array(50).fill('aaaa'), 'a', 100).length, 100)
})

test('a mark cuts the coloured parts of a line where it begins and ends', () => {
  const parts = [['const', 'keyword'], [' cup = 1', '']]
  assert.deepEqual(withMarks(parts, []), [['const', 'keyword', ''], [' cup = 1', '', '']])
  assert.deepEqual(withMarks(parts, [{ from: 3, to: 8 }, { from: 12, to: 13, now: true }]), [
    ['con', 'keyword', ''], ['st', 'keyword', 'hit'], [' cu', '', 'hit'], ['p = ', '', ''], ['1', '', 'now'],
  ])
})

test('the widest line counts Korean letters twice and tabs four times', () => {
  assert.equal(widest(['aaaa', '가나다', 'aaaaa']), '가나다')
  assert.equal(widest(['aaaa', '\t\t']), '\t\t')
  assert.equal(widest([]), '')
})

test('the name of a file and what is in it say how it is shown', () => {
  const text = { text: { text: '', cut: false } }
  const kind = (path, what = text) => kindOf({ path, what })
  assert.deepEqual(['a.js', 'A.SVG', 'a.md', 'a.html', 'a'].map((path) => kind(path)), ['text', 'svg', 'markdown', 'html', 'text'])
  assert.equal(kind('a.svg', { text: { text: '', cut: true } }), 'text')
  assert.equal(kind('a.txt', { picture: { base64: '', kind: 'image/png' } }), 'picture')
  assert.equal(kind('a.txt', { media: { kind: 'video/mp4' } }), 'media')
  assert.equal(kind('page.fig', 'other'), 'design')
  assert.equal(kind('a.bin', 'other'), 'other')
})

test('an SVG says how large it is', () => {
  assert.deepEqual(sizeOfSvg('<?xml version="1.0"?><!-- <svg width="1"> --><svg xmlns="x" width="48px" height=\'24\'>'), { width: 48, height: 24 })
  assert.deepEqual(sizeOfSvg('<svg viewBox="0 0 480 160.5"><rect width="3" height="4"/></svg>'), { width: 480, height: 161 })
  assert.deepEqual(sizeOfSvg('<svg width="100%" height="100%" viewBox="0,0,20,10">'), { width: 20, height: 10 })
  assert.equal(sizeOfSvg('<svg><rect width="3" height="4"/></svg>'), null)
  assert.equal(sizeOfSvg('no'), null)
})

test('a size is said in as few letters as possible', () => {
  assert.deepEqual([0, 999, 1536, 20_480, 1_572_864, 32 * 1024 ** 2].map(sizeText), ['0 B', '999 B', '1.5 KB', '20 KB', '1.5 MB', '32 MB'])
})

test('a time has hours only if there are any', () => {
  assert.deepEqual([0, 7.9, 75, 3599.5, 3675].map(timeText), ['0:00', '0:07', '1:15', '59:59', '1:01:15'])
})
