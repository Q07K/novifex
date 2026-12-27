import assert from 'node:assert/strict'
import { test } from 'node:test'
import { boxOf, keyOf, same, talkOf, tidyPath, within } from '../src/layout/same.js'

test('a chat has one tab for its changes, whichever file it shows', () => {
  const review = (chat, path) => ({ pane: 'review', chat, path })
  assert.ok(same(review('a', 'x.js'), review('a')))
  assert.ok(!same(review('a', 'x.js'), review('b', 'x.js')))
  assert.ok(!same(review('a'), { pane: 'chat', chat: 'a' }))
})

test('a design has one tab, also if nobody says which chat it belongs to', () => {
  const canvas = (folder, path, chat) => ({ pane: 'canvas', folder, path, chat })
  assert.ok(same(canvas('C:\\work', 'design/page.fig', 'a'), canvas('c:/work/', './design\\page.fig')))
  assert.ok(!same(canvas('C:/work', 'page.fig'), canvas('C:/copy', 'page.fig')))
})

test('other panes are the same only if all of it is', () => {
  assert.ok(same({ pane: 'worktrees', folder: 'a' }, { pane: 'worktrees', folder: 'a' }))
  assert.ok(!same({ pane: 'worktrees', folder: 'a' }, { pane: 'worktrees', folder: 'b' }))
  assert.ok(same({ pane: 'settings', page: 'looks' }, { pane: 'settings' }))
})

test('the files of a folder have one tab, and a file that was opened alone has its own', () => {
  const files = (folder, path, more) => ({ pane: 'files', folder, path, ...more })
  assert.ok(same(files('C:\\work', 'a.js'), files('c:/work/', 'b.js', { line: 3, chat: 'a' })))
  assert.ok(!same(files('C:/work', 'a.js'), files('C:/copy', 'a.js')))
  assert.ok(!same(files('C:/work', 'a.js'), files('C:/work', 'a.js', { alone: true })))
  assert.ok(same(files('C:/work', './a.js', { alone: true }), files('C:/work', 'a.js', { alone: true, line: 2 })))
})

test('every terminal has its own tab, and a chat has one for questions on the side and one for its context', () => {
  const terminal = (id, folder) => ({ pane: 'terminal', id, folder })
  assert.ok(same(terminal('a', 'C:/work'), { ...terminal('a'), shell: 'cmd' }))
  assert.ok(!same(terminal('a', 'C:/work'), terminal('b', 'C:/work')))
  for (const pane of ['side', 'context']) {
    assert.ok(same({ pane, chat: 'a', side: 'x' }, { pane, chat: 'a' }))
    assert.ok(!same({ pane, chat: 'a' }, { pane, chat: 'b' }))
  }
})

test('a tab with messages says which chat they are of, and which box is below them', () => {
  assert.equal(talkOf({ pane: 'chat', chat: 'a' }), 'a')
  assert.equal(talkOf({ pane: 'side', chat: 'a', side: 'q' }), 'q')
  // Before the first question, and in tabs that only belong to a chat, there are none.
  assert.equal(talkOf({ pane: 'side', chat: 'a' }), '')
  assert.equal(talkOf({ pane: 'review', chat: 'a' }), '')
  assert.deepEqual([{ pane: 'chat', chat: 'a' }, { pane: 'side', chat: 'a', side: 'q' }, { pane: 'new' }, { pane: 'review', chat: 'a' }].map(boxOf), ['a', 'side-a', 'new', ''])
})

test('only Windows takes two spellings of a name for one', () => {
  const files = (folder, path) => ({ pane: 'files', folder, path, alone: true })
  assert.ok(same(files('C:/Work', 'Read.me'), files('c:\\work', 'read.me')))
  assert.ok(same(files('//server/Work', 'a'), files('\\\\SERVER\\work', 'A')))
  assert.ok(!same(files('/home/me/Work', 'a.js'), files('/home/me/work', 'a.js')))
  assert.ok(!same(files('/home/me/work', 'Read.me'), files('/home/me/work', 'read.me')))
  assert.ok(same(files('/home/me/work/', './a.js'), files('/home/me/work', '/home/me/work/a.js')))
  // There a name can have a `\` in it.
  assert.ok(!same(files('/home/me', 'a\\b.js'), files('/home/me', 'a/b.js')))
  assert.equal(tidyPath('./a\\b.js', '/home/me'), 'a\\b.js')
  assert.equal(within('/home/me', '/home/Me/a.js'), '/home/Me/a.js')
})

test('a path is seen from its folder', () => {
  assert.equal(within('C:\\work\\app', 'c:/work/app/src/a.js'), 'src/a.js')
  assert.equal(within('C:/work/app', '.\\src\\a.js'), 'src/a.js')
  assert.equal(within('C:/work/app', 'C:/work/app-2/a.js'), 'C:/work/app-2/a.js')
  assert.equal(within('', 'a.js'), 'a.js')
  assert.equal(keyOf('C:/work', ''), 'c:/work/')
})
