// What this window shows: its tabs, and the panes they stand in. Everything else opens things only through `open`.
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { on } from '../engine.js'
import { beforeClose, closeWindow, inApp, keepPage } from '../host.js'
import { panes } from '../panes.js'
import { drafts } from '../pieces.js'
import { foldersIn, notice, readSettings, saveSettings, state } from '../store.js'
import { words } from '../words.js'
import { folderOf } from '../projects/rules.js'
import { chatFor } from './chats.js'
import { kept } from './kept.js'
import { enter, forgetPlace, isFree, rememberPlace, watchKeyboard } from './keyboard.js'
import { choose, leftOf, nextOf, together, withIt } from './row.js'
import { boxOf, keyOf, same, talkOf } from './same.js'
import { tearOff } from './travel.js'
import { CORNER, MOST, isPartOf, least, leaf, leaves, pack, place, regrow, roomFor, shapeOf, shareFor, split, takeLines, unpack, without } from './tree.js'

const address = new URLSearchParams(location.search).get('at')
/** The first window keeps its layout and lists the chats. Windows that were torn off have an `at` in their address. */
export const first = address === null

const t = words({
  en: { full: 'This pane cannot be split. It is too small, or there are four already.', stay: 'Tabs that stay open, because something in them is not saved or still runs: {n}' },
  ko: { full: '이 칸은 더 나눌 수 없습니다. 칸이 너무 작거나 이미 4개입니다.', stay: '저장하지 않은 것이 있거나 아직 실행 중인 탭 {n}개는 닫지 않았습니다.' },
})

/** Height of the row of tabs above each pane. */
export const BAR = 40

export const layout = reactive({
  /**
   * { id, at, unsaved, runs, begins }: `runs` says that closing it stops something, see unsaved.js. `begins`: its page is made though
   * nobody has seen it. This list is never sorted, because a page that moves inside the document loads again.
   * The order on the screen is in the panes.
   */
  tabs: [],
  /** The panes, see tree.js. */
  root: leaf(),
  /** The pane in use. */
  focus: '',
  /** The space for all panes in pixels. */
  size: { w: 0, h: 0 },
  /** Too narrow for the list next to a pane. Then it lies over the panes while `over` is true. */
  narrow: false,
  over: false,
  /** What is open above everything: { name: 'switch' }, 'keys', { name: 'rename', chat }, 'remove', { name: 'unsaved', tab }, 'runs', { name: 'project', folder } or 'removeProject'. */
  dialog: null,
  /** The tab in use. */
  get active() {
    return used().active
  },
})

/** The list on the left. */
export const side = first ? kept('novifex-side', { open: true, width: 240, folded: [], sort: 'changed', rising: false }) : reactive({ open: false, width: 240, folded: [], sort: 'changed', rising: false })
export const listOpen = computed({
  get: () => (layout.narrow ? layout.over : side.open),
  set(value) {
    if (layout.narrow) layout.over = value
    else side.open = value
    // The keyboard must not stay on a list that is gone. On the button for the list, it can.
    if (!value) nextTick(() => isFree() && enter(layout.active))
    else if (layout.narrow) nextTick(() => document.getElementById('chats')?.focus())
  },
})

export const used = () => leaves(layout.root).find(({ id }) => id === layout.focus) ?? leaves(layout.root)[0]
export const homeOf = (id) => leaves(layout.root).find(({ tabs }) => tabs.includes(id))
export const tabOf = (id) => layout.tabs.find((tab) => tab.id === id)

const corner = inApp ? CORNER : 0

/** Where every pane is. If the window is too small for all of them, one pane shows every tab until there is room again. */
export const shown = computed(() => {
  const box = { x: 0, y: 0, ...layout.size }
  const need = least(layout.root, corner)
  if (layout.root.tabs || (need.w <= box.w && need.h <= box.h)) return place(layout.root, box, corner)
  return { small: true, leaves: [{ leaf: { ...used(), tabs: leaves(layout.root).flatMap(({ tabs }) => tabs) }, box }], forks: [] }
})

/** The row that a tab stands in on the screen. In a small window, one row has the tabs of all panes. */
const rowOf = (id) => shown.value.leaves.find(({ leaf: { tabs } }) => tabs.includes(id))?.leaf
/** What lies between two pages, and between a page and the edge of the window. */
export const GAP = 6
/**
 * The page of a pane with its edge, one pixel wide: a sheet of its own. Above, it begins below the row of tabs. On the left it lies on the
 * last line of the list or of what the pane before leaves free, and without a list it keeps away from the edge of the window.
 */
export function pageOf({ x, y, w, h }) {
  const left = x || (listOpen.value && !layout.narrow) ? x - 1 : GAP
  const right = x + w - GAP - Number(x + w < layout.size.w)
  return { x: left, y: y + BAR, w: right - left, h: h - BAR - GAP }
}

/** The tabs of a row that are chosen together. The shown one is always one of them. */
export const chosenIn = (row) => leftOf(row.tabs, row, row.active).chosen
/** All that goes with a tab, in the order of the row: those that are chosen together with it, or only this one. */
export function allWith(id) {
  const row = rowOf(id)
  return row ? withIt(row.tabs, chosenIn(row), id) : [id]
}

/** The boxes of the tabs that can be seen, by id. */
export const seen = computed(() => new Map(shown.value.leaves.map(({ leaf: { active }, box }) => [active, box])))

/** Whether a tab that shows this is in front in some pane. */
export const isSeen = (at) => layout.tabs.some((tab) => same(tab.at, at) && seen.value.has(tab.id))

/** Whether the messages of this chat are in front in some pane. */
export const isRead = (chat) => [...seen.value.keys()].some((id) => id && talkOf(tabOf(id).at) === chat)

/**
 * Whether something is next to a chat: opened there, or for no chat, or in front of the person together with it. "" is for a chat
 * that begins now.
 */
export function isBeside(at, chat, onScreen = isSeen(at)) {
  if (at.chat && at.chat === chat) return true
  const isHere = chat ? layout.tabs.some((tab) => talkOf(tab.at) === chat) : true
  return isHere && (!at.chat || (onScreen && (!chat || isRead(chat))))
}

/** Whether a pane can be cut on this side for these tabs. */
export function canSplit(pane, where, moving = []) {
  // A pane that all its tabs leave is gone afterwards.
  const stay = leaves(layout.root).filter(({ tabs }) => !tabs.length || tabs.some((id) => !moving.includes(id)))
  if (shown.value.small || !stay.some(({ id }) => id === pane)) return false
  const { box } = shown.value.leaves.find(({ leaf: { id } }) => id === pane)
  const atCorner = box.y === 0 && box.x + box.w > layout.size.w - 1
  return stay.length < MOST && roomFor(where, box, atCorner ? corner : 0)
}

const chatOf = (pane) => tabOf(pane.active)?.at.chat
/** The chats that were used in this window. The last one is the newest. */
let recent = []
watch(() => chatOf(used()), (chat) => chat && (recent = [...recent.filter((other) => other !== chat), chat]))
/** The chat that a new tab of this pane belongs to, if there is one near. */
export const chatNear = (pane) => chatFor(chatOf(pane), shown.value.leaves.map(({ leaf }) => chatOf(leaf)), recent)

export const isIn = (folder, other = '') => keyOf(folder, '') === keyOf(other, '')
/** The chat in view that works in this folder, or in any without one. Of several, the one used last. */
export function chatIn(folder, fits) {
  const all = shown.value.leaves.map(({ leaf }) => chatOf(leaf)).filter((chat) => fits(state.cards[chat]) && (!folder || isIn(folder, state.cards[chat].folder)))
  return chatFor(undefined, all, recent)
}
/** Whether the canvas of this folder is open in this window. Without a design in it, the model can begin one. */
export const hasCanvas = (folder) => layout.tabs.some(({ at }) => at.pane === 'canvas' && isIn(folder, at.folder || state.cards[at.chat]?.folder))

/** The folder that a new chat would begin in, if its tab is open, or ''. */
export const newFolder = () => layout.tabs.find(({ at }) => at.pane === 'new')?.at.folder ?? ''

const needsChat = ['chat', 'review', 'artifacts', 'side', 'context']
/** Whether a tab can show this. It can come from the settings, the address or another window. */
export const fine = (at) => typeof at === 'object' && at !== null && Object.hasOwn(panes, at.pane) && (typeof at.chat === 'string' || !needsChat.includes(at.pane))

/** Whether something was written there and not sent. */
export function written(at) {
  const draft = drafts[boxOf(at)]
  return Boolean(draft && (draft.text.trim() || draft.pieces.length))
}

/** Puts a tab in front and uses its pane. Only one pane at a time has several that are chosen. */
function front({ active, chosen = [], anchor = active }) {
  for (const pane of leaves(layout.root)) pane.chosen = []
  const pane = homeOf(active)
  Object.assign(pane, { active, chosen, anchor })
  layout.focus = pane.id
}

/** Shows a tab that is there and uses its pane. */
export function show(id) {
  front({ active: id })
  enter(id)
}

/** A press on a tab as in Chrome: with `shift` or `ctrl`, several are chosen. See `choose` in row.js. */
export function pick(id, how) {
  const row = rowOf(id)
  front(choose(row.tabs, { ...row, chosen: chosenIn(row) }, id, how))
}

/** Puts a tab in front of those that are chosen with it. */
export const lead = (id) => front({ active: id, chosen: allWith(id) })

/** Gives the keyboard to the tab in use. While several are chosen, it stays at the tab, because the next key is for all of them. */
export function enterTab() {
  if (allWith(layout.active).length > 1) focusTab()
  else enter(layout.active)
}
/** The row must not move for this: the mouse may be on it. */
const focusTab = () => nextTick(() => document.getElementById(`tab-${layout.active}`)?.focus({ preventScroll: true }))

function takeOut(ids) {
  for (const pane of leaves(layout.root)) {
    if (!pane.tabs.some((id) => ids.includes(id))) continue
    pane.active = nextOf(pane.tabs, { active: pane.active, chosen: chosenIn(pane) }, ids)
    pane.tabs = pane.tabs.filter((id) => !ids.includes(id))
  }
}

function dropEmpty() {
  for (const { id, tabs } of leaves(layout.root)) if (!tabs.length) layout.root = without(layout.root, id)
  layout.focus = used().id
}

/**
 * Moves a tab, or several in this order. `to` is { pane, side, at } to cut the pane, { before } for the place before another tab, or
 * { pane } for its end.
 */
export function put(id, { pane, side: where = '', before = '', at }) {
  const ids = [id].flat()
  const cut = where && canSplit(pane, where, ids)
  const goal = homeOf(before) ?? leaves(layout.root).find((one) => one.id === pane)
  const row = together(goal.tabs, ids, before)
  takeOut(ids)
  if (cut) layout.root = split(layout.root, pane, where, leaf(ids), at)
  else Object.assign(goal, { tabs: row, active: ids.at(-1) })
  dropEmpty()
}

/**
 * The tab that shows this, with what is new about it, or a new one. Of several that come from another window, only one is in front, but
 * the others must take over at once what goes on in them. Otherwise it ends when that window closes.
 */
function tabFor(at, id = crypto.randomUUID()) {
  const tab = layout.tabs.find((tab) => same(tab.at, at))
  if (!tab) layout.tabs.push({ id, at, unsaved: false, begins: Boolean(panes[at.pane].goesOn) })
  else if (tab.at !== at) tab.at = { ...tab.at, ...at }
  return tab?.id ?? id
}

/**
 * Adds a tab or finds the one that shows the same, and puts it there. With a list of them, they stand there together in this order and
 * stay chosen, and number `held` is in front. A new tab can get the `id` of an old one.
 */
export function bring(at, to, { id, held = 0 } = {}) {
  const ids = [at].flat().map((one) => tabFor(one, id))
  // Two of them may show the same here.
  const chosen = [...new Set(ids)]
  put(chosen, to)
  front({ active: ids[held], chosen })
  enterTab()
}

/** The pane next to the one in use, or the place for a new one. */
function beside() {
  const next = nextTo(used())
  if (next) return { pane: next.id }
  const pane = used().id
  return { pane, side: ['right', 'bottom'].find((where) => canSplit(pane, where)) }
}

/**
 * Shows something: open({ pane: 'chat', chat: 'abc' }). The panes are in panes.js.
 * where: "here" (a tab in the pane in use, which gets the keyboard), "side" (next to it, and everything else stays as it is, so
 * this is for whatever the person did not ask for) or "window" (a window of its own).
 */
export function open(at, { where = 'here' } = {}) {
  if (where === 'window') return tearOff([at])
  layout.over = false
  const here = used()
  const old = tabOf(here.active)
  let tab = layout.tabs.find((tab) => same(tab.at, at))
  // Without a folder, it is for the project the person looks at. A page with something written on it stays as it is.
  if (at.pane === 'new' && !at.folder) {
    const folder = folderOf(old?.at ?? {}, state.cards) || folderOf({ chat: chatNear(here) }, state.cards)
    at = tab && (tab === old || written(tab.at)) ? tab.at : folder ? { ...at, folder } : at
  }
  if (tab?.at.pane === 'new' && JSON.stringify(tab.at) !== JSON.stringify(at)) {
    // Another folder. The message is kept in the drafts, so a fresh page is enough.
    remove(tab.id, true)
    tab = null
  }
  const isNew = !tab
  if (isNew) layout.tabs.push((tab = { id: crypto.randomUUID(), at, unsaved: false }))
  // Whoever opens it may not say everything, for example which chat a design belongs to. With its own `at` it only comes to
  // the front: a browser would go back to the address it began with.
  else if (tab.at !== at) tab.at = { ...tab.at, ...at }

  if (where === 'side' && (isNew ? here.tabs.length : here.tabs.length > 1 && here.tabs.includes(tab.id))) put(tab.id, beside())
  else if (isNew) {
    const n = here.tabs.indexOf(old?.id)
    here.tabs.splice(n < 0 ? here.tabs.length : n + 1, 0, tab.id)
    // An empty "New chat" makes room for the chat, as an empty tab of a browser does.
    if (at.pane === 'chat' && old?.at.pane === 'new' && !written(old.at)) remove(old.id, true)
  }
  dropEmpty()
  if (where !== 'side') return show(tab.id)
  const home = homeOf(tab.id)
  Object.assign(home, { active: tab.id, chosen: [] })
  if (shown.value.small) layout.focus = home.id
}

/**
 * Shows what the model of a chat opens or uses: what is new next to the chat, and a tab that is there in its pane. It covers neither
 * the chat nor what the person uses, because the next letters that they type would go there. Says whether it can be seen.
 */
export function showFor(chat, at) {
  const talk = homeOf(layout.tabs.find((tab) => talkOf(tab.at) === chat)?.id) ?? used()
  let tab = layout.tabs.find((tab) => same(tab.at, at))
  if (tab) {
    if (tab.at !== at) tab.at = { ...tab.at, ...at }
    const home = homeOf(tab.id)
    if (home !== talk && home !== used()) Object.assign(home, { active: tab.id, chosen: [] })
    return isSeen(at)
  }
  layout.tabs.push((tab = { id: crypto.randomUUID(), at, unsaved: false, begins: true }))
  const next = nextTo(talk)
  const front = new Map([talk, used()].map((pane) => [pane, pane.active]))
  put(tab.id, next ? { pane: next.id } : { pane: talk.id, side: ['right', 'bottom'].find((where) => canSplit(talk.id, where)) })
  const home = homeOf(tab.id)
  if (front.get(home)) home.active = front.get(home)
  // The tabs that were chosen here are not in front any more, and must not come back as chosen.
  else home.chosen = []
  return isSeen(at)
}

/** Shows something in order to write there: the keyboard goes to its message box, not to where it was. */
export function openToWrite(at) {
  open(at)
  rememberPlace(layout.active, null)
}

/**
 * Shows something next to a tab that nobody asked for. It takes neither the keyboard nor the pane in use, and without
 * room for it nothing happens. In a pane that shows something already, it waits behind that.
 */
export function offer(at, id) {
  if (shown.value.small || layout.tabs.some((tab) => same(tab.at, at))) return
  const pane = homeOf(id).id
  const all = leaves(layout.root)
  const other = all.find((leaf) => leaf.id !== pane && leaf.id !== used().id)
  // Three panes on top of each other are too low for anything.
  const side = (all.length > 1 ? ['right'] : ['right', 'bottom']).find((where) => canSplit(pane, where))
  if (!other && !side) return
  const tab = { id: crypto.randomUUID(), at, unsaved: false }
  const front = other?.active
  layout.tabs.push(tab)
  put(tab.id, other ? { pane: other.id } : { pane, side })
  if (front) other.active = front
}

/** The pane after this one, or before it. */
const nextTo = (pane) => {
  const all = leaves(layout.root)
  const n = all.indexOf(pane)
  return all[n + 1] ?? all[n - 1]
}

/**
 * Shows the questions beside a chat, for { chat, side } as in panes.js, and gives them the keyboard. Their tab is next to
 * the chat or, without room for two panes, right after it. Without `side`, they are as they were when the tab was closed.
 */
export function openAside(at) {
  at = { pane: 'side', ...at }
  layout.over = false
  const fits = (tab) => same(tab.at, at)
  const old = layout.tabs.find(fits)
  if (old) {
    old.at = { ...old.at, ...at }
    rememberPlace(old.id, null)
    return show(old.id)
  }
  at = { ...closed.findLast(fits)?.at, ...at }
  const chat = layout.tabs.find((tab) => same(tab.at, { pane: 'chat', chat: at.chat }))
  const home = homeOf(chat?.id) ?? used()
  const next = nextTo(home)
  if (next) return bring(at, { pane: next.id })
  const share = shareFor(layout.size.w)
  if (share && home.tabs.length) return bring(at, { pane: home.id, side: 'right', at: share })
  bring(at, { pane: home.id, before: home.tabs[home.tabs.indexOf(chat?.id ?? home.active) + 1] })
}

const closed = reactive([])
export const canReopen = computed(() => closed.length > 0)

/** A window that was torn off is of no use without tabs. */
const finish = () => keepPage('').finally(closeWindow)

/** Takes a tab away, or several together, without a question. `quiet`: another one takes its place at once. */
export function remove(id, quiet = false) {
  const ids = [...new Set([id].flat())].filter(tabOf)
  if (!ids.length) return
  const onTab = ids.some((one) => document.activeElement?.id === `tab-${one}`)
  takeOut(ids)
  ids.forEach(forgetPlace)
  for (const one of ids) layout.tabs.splice(layout.tabs.findIndex((tab) => tab.id === one), 1)
  if (quiet) return
  dropEmpty()
  if (!first && !layout.tabs.length) return finish()
  if (onTab && layout.active) focusTab()
  else if (isFree()) enter(layout.active)
}

/** Closes tabs in which nothing would be lost. `reopen` finds their places, the last one first. */
function shut(ids) {
  const all = ids.map((id) => ({ id, at: tabOf(id).at, home: homeOf(id) }))
  closed.push(...all.map(({ id, at, home }) => ({ id, at, pane: home.id, before: home.tabs[home.tabs.indexOf(id) + 1] })))
  closed.splice(0, closed.length - 20)
  remove(ids)
  for (const { at } of all) panes[at.pane].closed?.(at)
}

/** Closes a tab. If something would be lost, it asks first, unless the person is `sure`. */
export function close(id, { sure = false } = {}) {
  const tab = tabOf(id)
  if (!tab) return
  if (!sure && (tab.unsaved || tab.runs)) return void (layout.dialog = { name: tab.unsaved ? 'unsaved' : 'runs', tab: id })
  shut([id])
}

/** Closes these. Those with unsaved work stay, and those in which something runs. */
function closeSome(ids) {
  const stay = ids.filter((id) => tabOf(id).unsaved || tabOf(id).runs)
  shut(ids.filter((id) => !stay.includes(id)))
  if (stay.length) notice(t('stay', { n: stay.length }), 'hint')
}

/** Closes a tab and all that are chosen with it. */
export function closeAll(id) {
  const ids = allWith(id)
  if (ids.length > 1) closeSome(ids)
  else close(id)
}

/** Closes the other tabs of its row. Those that are chosen with it stay. */
export const closeOthers = (id) => closeSome(rowOf(id).tabs.filter((other) => !allWith(id).includes(other)))

/**
 * The panes before the first of several that went one after the other. With it, all of them come back to their places, whichever comes
 * first. As soon as there is a pane that it does not have, it is over.
 */
let whole = null
/** The pages that a window shows until its tabs come back. */
const fillers = new Set()

/** Closes these tabs at once, without a question. It gives a function that puts them back where they were, also in panes that went with them. */
export function closeTogether(ids) {
  if (!whole || !isPartOf(whole, layout.root)) whole = shapeOf(layout.root)
  else takeLines(whole, layout.root)
  const shape = whole
  const places = leaves(layout.root).map(({ id, tabs, active }) => ({ pane: id, tabs: [...tabs], active }))
  const gone = new Map(ids.map((id) => [id, tabOf(id).at]))
  remove(ids, true)
  dropEmpty()
  // A window of its own would close, and with it the way back. So it shows a page of another project meanwhile.
  if (!first && !layout.tabs.length) {
    open({ pane: 'new', folder: foldersIn(state.cards).find((folder) => ![...gone.values()].some((at) => isIn(folder, folderOf(at, state.cards)))) })
    fillers.add(layout.active)
  } else enter(layout.active)
  for (const at of gone.values()) panes[at.pane].closed?.(at)
  return () => {
    layout.root = regrow(shape, layout.root)
    for (const { pane, tabs, active } of places) {
      for (const [n, id] of tabs.entries()) {
        const at = gone.get(id)
        if (!at || (at.chat && !state.cards[at.chat]) || layout.tabs.some((tab) => same(tab.at, at))) continue
        const home = leaves(layout.root).find((leaf) => leaf.id === pane) ?? used()
        layout.tabs.push({ id, at, unsaved: false })
        home.tabs = together(home.tabs, [id], tabs.slice(n + 1).find((next) => home.tabs.includes(next)))
        // In another pane it must not cover what the person looks at.
        if (!home.active || (active === id && home.id === pane)) home.active = id
      }
    }
    for (const id of fillers) if (layout.tabs.length > 1 && tabOf(id) && !written(tabOf(id).at)) remove(id, true)
    dropEmpty()
    enter(layout.active)
  }
}

export function reopen() {
  const last = closed.pop()
  if (!last) return
  // Its chat is gone, or somebody opened it again in another way.
  if ((last.at.chat && !state.cards[last.at.chat]) || layout.tabs.some((tab) => same(tab.at, last.at))) return reopen()
  const old = leaves(layout.root).find(({ id }) => id === last.pane)
  if (!old && last.at.pane === 'side') return openAside(last.at)
  const pane = old ?? used()
  // With its old id, the tabs that were closed before it find their place next to it.
  bring(last.at, { pane: pane.id, before: homeOf(last.before) ? last.before : '' }, { id: last.id })
}

/** Moves a tab and all that are chosen with it, as `put` does. They stay chosen, and this one stays in front. */
export function moveAll(id, to) {
  const chosen = allWith(id)
  put(chosen, to)
  front({ active: id, chosen })
  enterTab()
}

/** Cuts the pane of a tab. The tab moves there, with all that are chosen with it; if nothing would be left, a new chat opens there. */
export function splitWith(id, where) {
  const pane = id ? homeOf(id) : used()
  if (!canSplit(pane.id, where)) return notice(t('full'), 'hint')
  if (allWith(id).length < pane.tabs.length) moveAll(id, { pane: pane.id, side: where })
  else bring({ pane: 'new' }, { pane: pane.id, side: where })
}

/** Moves the tab in use one place, or to the next pane if it is the last. What is chosen with it comes along. */
export function moveTab(step) {
  const id = layout.active
  if (!id) return
  const { tabs } = rowOf(id)
  const ids = allWith(id)
  /** The tab that they go past. */
  const n = tabs.indexOf(step < 0 ? ids[0] : ids.at(-1)) + step
  const all = leaves(layout.root)
  const next = all[all.indexOf(used()) + step]
  const home = homeOf(tabs[n])
  // In a small window, the next one in the row can be in another pane.
  if (home) moveAll(id, { pane: home.id, before: step < 0 ? tabs[n] : home.tabs[home.tabs.indexOf(tabs[n]) + 1] })
  else if (next) moveAll(id, { pane: next.id })
}

/** Shows the next (1) or previous (-1) tab of the pane in use. */
export function step(by) {
  const { tabs, active } = shown.value.leaves.find(({ leaf: { id } }) => id === used().id).leaf
  if (tabs.length) show(tabs.at((tabs.indexOf(active) + by) % tabs.length))
}

/** Shows tab `n` of the pane in use. Nine is the last one. */
export function stepTo(n) {
  const { tabs } = shown.value.leaves.find(({ leaf: { id } }) => id === used().id).leaf
  const id = n === 9 ? tabs.at(-1) : tabs[n - 1]
  if (id) show(id)
}

on('chat.removed', ({ chat }) => {
  const its = layout.tabs.filter(({ at }) => at.chat === chat)
  // A page or a drawing goes on without the chat.
  for (const { id, at } of its) needsChat.includes(at.pane) ? remove(id) : delete at.chat
  for (const { at } of layout.tabs) if (at.side === chat) at.side = ''
})

// The layout of the first window is kept in the settings, those of the others in their address.
const VERSION = 1
const restored = ref(false)
let saved = ''
let timer

const packed = () => JSON.stringify({ version: VERSION, focus: leaves(layout.root).indexOf(used()), panes: pack(layout.root, (id) => tabOf(id)?.at) })

async function save() {
  const text = packed()
  if (text === saved) return
  saved = text
  if (!first) return keepPage(`?at=${encodeURIComponent(text)}`)
  // Another window may have changed the settings. If they cannot be written, the layout is not worth a message.
  await readSettings()
    .then(() => saveSettings({ screen: { ...state.settings.values.screen, layout: JSON.parse(text) } }))
    .catch(() => {})
}

// A change of the last second. An engine that does not answer cannot hold the window for this.
beforeClose.add(async () => {
  clearTimeout(timer)
  if (restored.value) await Promise.race([save(), new Promise((done) => setTimeout(done, 500))])
  return true
})

function restore(old) {
  const found = old?.version === VERSION ? unpack(old.panes, (at) => fine(at) && (!at.chat || state.cards[at.chat])) : null
  if (found) {
    layout.tabs = found.tabs.map((tab) => ({ ...tab, unsaved: false }))
    layout.root = found.root
    layout.focus = (leaves(found.root)[old.focus] ?? leaves(found.root)[0]).id
  }
  enter(layout.active)
  saved = packed()
  restored.value = true
}

/** Fills the window: what its address says, or what was open last time. Without either, the start page shows. */
export function begin() {
  watchKeyboard(() => layout.active)
  let old
  try {
    old = JSON.parse(address)
  } catch {}
  // A tab that was just torn off, or a window from last time.
  if (fine(old)) {
    open(old)
    restored.value = true
  } else {
    enter('')
    watch(() => state.ready, () => {
      restore(first ? state.settings.values.screen?.layout : old)
      if (!first && !layout.tabs.length) finish()
    }, { once: true })
  }
  watch(() => restored.value && packed(), () => {
    clearTimeout(timer)
    timer = setTimeout(save, 1000)
  })
}
