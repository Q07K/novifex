import assert from 'node:assert/strict'
import { test } from 'node:test'
import { rowsOf } from '../src/layout/chats.js'
import { chatsIn, linesOf, nameFrom, samplesOf, tabsIn, takeAway } from '../src/projects/dialogs.js'
import { looksWith, projectsOf } from '../src/projects/rules.js'

const [SHOP, COPY, BLOG] = ['C:\\work\\shop', 'C:\\home\\shop-1', 'C:\\work\\blog']
const card = (id, more) => ({ id, title: id, folder: SHOP, kind: 'main', state: 'idle', changed: 0, ...more })
const byId = (...cards) => Object.fromEntries(cards.map((one) => [one.id, one]))
const cards = byId(
  card('login'),
  card('ask', { kind: 'side', parent: 'login' }),
  card('helper', { kind: 'agent', parent: 'login', folder: 'C:\\elsewhere', state: 'writing' }),
  card('deeper', { kind: 'agent', parent: 'helper' }),
  card('fork', { kind: 'fork', parent: 'login', folder: 'c:/work/shop/' }),
  card('copy', { folder: COPY, copy_of: SHOP }),
  card('alone', { kind: 'side', parent: 'gone' }),
  card('list', { folder: BLOG }),
  card('test', { kind: 'test' }),
  card('of a test', { kind: 'agent', parent: 'test' }),
)
const ids = (chats) => Object.fromEntries(chats.map(({ card, family }) => [card.id, family.map(({ id }) => id)]))

test('the chats of a project are those below its name in the list, with all that belongs to them', () => {
  const chats = chatsIn(SHOP, cards)
  assert.deepEqual(ids(chats), { login: ['ask', 'helper', 'deeper'], fork: [], copy: [], alone: [] })
  const rows = rowsOf(cards)
  const below = rows.slice(rows.findIndex((row) => row.name === 'shop') + 1).filter((row, n, all) => all.slice(0, n + 1).every(({ kind }) => kind === 'chat'))
  assert.deepEqual(below.map(({ id }) => id).sort(), chats.map(({ card }) => card.id).sort())
  assert.deepEqual(chatsIn('C:\\work\\pinned', cards), [])
})

const needsChat = ({ pane }) => ['chat', 'review'].includes(pane)
const tab = (id, at, more) => ({ id, at, unsaved: false, ...more })
const tabs = [
  tab('chat', { pane: 'chat', chat: 'login' }),
  tab('edited', { pane: 'chat', chat: 'copy' }, { unsaved: true }),
  tab('file', { pane: 'files', folder: 'c:/work/shop' }),
  tab('comment', { pane: 'files', folder: COPY }, { unsaved: true }),
  tab('shell', { pane: 'terminal', folder: SHOP }, { runs: true }),
  tab('page', { pane: 'browser', chat: 'fork' }),
  tab('other', { pane: 'chat', chat: 'list' }),
  tab('settings', { pane: 'settings' }, { unsaved: true }),
  tab('nowhere', { pane: 'browser' }),
]
const names = (list) => list.map(({ id }) => id)

test('the tabs of a project go, but not those that hold something and can do without a chat', () => {
  const { its, going, staying, losing } = tabsIn(SHOP, tabs, cards, needsChat)
  assert.deepEqual(names(its), ['chat', 'edited', 'file', 'comment', 'shell', 'page'])
  assert.deepEqual(names(going), ['chat', 'edited', 'file', 'page'])
  assert.deepEqual(names(staying), ['comment', 'shell'])
  assert.deepEqual(names(losing), ['edited'])
  // A project in the root of a disk has no share in the tabs without one.
  assert.deepEqual(tabsIn('/', tabs, cards).its, [])
})

test('the question says what goes and what stays, and nothing that is not so', () => {
  const ask = (chats, some) => {
    const { going, staying, losing } = tabsIn(SHOP, some, cards, needsChat)
    return linesOf({ folder: SHOP, chats, tabs: { going: going.length, staying: staying.length, losing: losing.length } })
  }
  assert.deepEqual(ask(chatsIn(SHOP, cards), tabs), [
    ['chats', { n: 4 }],
    ['family', { n: 3 }],
    ['tabsToo', {}],
    ['losing', { n: 1 }],
    ['staying', { n: 2 }],
    ['busy', { title: 'login' }],
    ['copies', { n: 1 }],
    ['folder', { folder: SHOP }],
  ])
  const plain = (id, more) => ({ card: card(id, more), family: [] })
  assert.deepEqual(ask([plain('a')], []), [['chats', { n: 1 }], ['folder', { folder: SHOP }]])
  assert.deepEqual(ask([], [tabs[2]]), [['tabs', {}], ['folder', { folder: SHOP }]])
  assert.deepEqual(ask([], [tabs[4]]), [['staying', { n: 1 }], ['folder', { folder: SHOP }]])
  // Two chats in one copy, and one whose copy is gone.
  const copies = [plain('a', { copy_of: SHOP, folder: COPY, state: 'running' }), plain('b', { copy_of: SHOP, folder: 'c:/home/shop-1', state: 'asking' }), plain('c', { copy_of: SHOP, folder: 'C:\\home\\shop-2', gone: true })]
  assert.deepEqual(ask(copies, []), [['chats', { n: 3 }], ['allBusy', { n: 2 }], ['copies', { n: 1 }], ['folder', { folder: SHOP }]])
})

test('helpers go before their chat, and one that is refused holds up no other', async () => {
  const asked = []
  const remove = async (id) => {
    asked.push(id)
    if (id === 'helper') throw Error('It does not stop.')
  }
  assert.deepEqual(await takeAway(chatsIn(SHOP, cards), remove), { gone: ['ask', 'fork', 'copy', 'alone'], stayed: [{ title: 'login', why: 'It does not stop.' }], n: 3 })
  assert.deepEqual(asked, ['ask', 'helper', 'fork', 'copy', 'alone'])
  // Only a helper went.
  assert.deepEqual(await takeAway(chatsIn(SHOP, cards).slice(0, 1), remove), { gone: ['ask'], stayed: [{ title: 'login', why: 'It does not stop.' }], n: 1 })
  assert.deepEqual(await takeAway([], remove), { gone: [], stayed: [], n: 0 })
})

test('a name that nobody changed does not become one of its own', () => {
  const twins = byId(card('a', { folder: 'C:\\a\\web' }), card('b', { folder: 'C:\\b\\web' }))
  const project = [...projectsOf(twins).values()][0]
  assert.equal(project.name, 'a/web')
  assert.equal(nameFrom(project.name, project), '')
  assert.equal(nameFrom('  ', project), '')
  assert.equal(nameFrom(' 가게 ', project), '가게')
  assert.equal(looksWith({}, project.folder, { name: nameFrom(project.name, project), colour: 'blue' })['c:/a/web/'].name, '')
})

test('the preview shows two tabs that the project has or could have', () => {
  const panes = (active, some) => samplesOf(SHOP, some, cards, active).map(({ pane }) => pane)
  assert.deepEqual(panes('shell', tabs), ['terminal', 'chat'])
  assert.deepEqual(panes('other', tabs), ['chat', 'chat'])
  assert.deepEqual(panes('other', [tabs[2]]), ['files', 'new'])
  assert.deepEqual(panes('', []), ['new', 'files'])
})
