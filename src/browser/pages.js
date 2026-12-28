// The pages of the browser panes in this window. They live here and not in the panes, because the model goes on using a
// page while its tab is behind another one.
import { markRaw, reactive, shallowReactive, toRaw } from 'vue'
import { serveTools } from '../app-tools.js'
import { pictureFrom, SHARP } from '../chat/pictures.js'
import { boardOf, dropBoards, pinsOf } from '../comments/board.js'
import { chatFor } from '../comments/sent.js'
import { on, unpack } from '../engine.js'
import { clearPages, devtools, inApp, newPage, onPage, pagePicture } from '../host.js'
import { hush } from '../layout/card.js'
import { isBeside, layout, newFolder, showFor } from '../layout/layout.js'
import { attempt, state } from '../store.js'
import { covers, hostOf, isHere, isPartOf, isWeb, siteOf, whyNot } from './addresses.js'
import { drawnPage } from './drawn.js'
import { UNBORN, driver, within } from './drive.js'
import { pointerIn, pointerOf } from './pointer.js'
import { nameUrl } from './titles.js'

/** After its last use by the model, a hidden page falls asleep. */
const AWAKE = 60_000
/** Longer than this, nobody waits for the picture of a page that makes room. */
const PICTURE = 250
/** So long the model waits for the picture of a page. */
const SHOT = 4000
/** Longer than this, the model does not wait for a server. */
const LOADING = 15_000
/** Making a view starts a program of the system, which can take ten seconds. */
const BIRTH = 30_000
/** A page on the screen is asked this often whether it still does something, and has so long to answer. */
const PULSE = 2000
const SILENCE = 4000
/** The person hears about a server that needs longer than this. */
const SLOW = 8000
/** For a page where nothing came: no error, and no page either. The number of browser.rs for something that was stopped. */
const STOPPED = 14

const pause = (ms) => new Promise((done) => setTimeout(done, ms))
async function until(fine, ms) {
  for (const end = Date.now() + ms; !fine() && Date.now() < end; ) await pause(50)
}

const pages = shallowReactive([])
/** The page that the model of a chat used last. */
const used = new Map()
/** What the rules and the person were asked about last, by chat: { page, document }. */
const asked = new Map()
let count = 0
const cleared = inApp ? clearPages().catch(() => {}) : null

/** A page that nobody sees yet. `at` is what its tab holds: { pane, url, chat }. */
function make(at) {
  const page = reactive({
    id: `page-${++count}`,
    /** What the model calls it. */
    tab: count,
    at,
    url: '',
    title: '',
    loading: false,
    /** The address that is on its way, since when, and whether that is long. The page before stays until something comes. */
    next: '',
    since: 0,
    late: false,
    /** The address that we asked for, until it comes or not. */
    going: '',
    /** Counts how often we asked, because a newer address makes an older one void. */
    asked: 0,
    /** The number of the open page, see browser.rs, and how many there were. */
    document: 0,
    came: 0,
    back: false,
    forward: false,
    /** Whether its view is one for pages from outside. They live apart from those of this computer, see browser.rs. */
    outside: false,
    /** Addresses before and after those that the view itself can go back and forward to. The next one is the last. */
    past: [],
    ahead: [],
    /** An address outside this computer that it wants to go to, or send a `form` to. Only the person can say yes. */
    wanted: '',
    form: false,
    /** Hosts outside this computer that a page of this computer wanted something from. */
    parts: [],
    /** Why nothing can be seen: a number as in `Event::At` of browser.rs, "gone", or what the app said. */
    failed: null,
    /** Something it wanted that is not possible here: { name } of a text and what is in it. */
    note: null,
    /** What the person wants to pick stays under the glass of page.js until they end it. */
    picking: false,
    /** The elements they have picked, how many more did not fit, and what comes of the search for their code. */
    picked: [],
    left: 0,
    known: null,
    /** Where they pressed in the last one, or the comment whose pin they pressed. Then the size of the page. */
    spot: null,
    pin: null,
    width: 0,
    height: 0,
    /** The page has found these by itself, so the keyboard stays where it is. */
    found: false,
    /** Its comments, see boardOn. */
    board: `web-${crypto.randomUUID()} `,
    /** Picked elements and the open comment that have to be found in a page that came anew, and whether some are gone. */
    sought: [],
    reopen: '',
    lost: false,
    /** The kind of question that a script of the page asks, such as "alert". It waits until then. */
    asking: '',
    /** The same with its words, { type, message, answer }, for a page that we draw. The others show it themselves. */
    says: null,
    /** What it asks the person because of something the model did. */
    question: '',
    /** It does not answer. */
    stuck: false,
    /** The model has opened it. The others are of the person. */
    own: false,
    /** The model works on it, and the chat that did so last. */
    busy: false,
    by: '',
    /** Stands in for the page while something of ours lies over it. */
    picture: '',
    covered: false,
    /** The Tab key left the page: { back }. */
    tabbed: null,
    shown: false,
    ready: null,
    drive: null,
    /** Only for a page that we draw: what shows it, see drawn.js, and the open list of a field, see PageList.vue. */
    drawn: null,
    list: null,
    /**
     * Hosts outside this computer that the person allowed for the model, not only for themselves: "chat host" for an address that the
     * model opened, with those below it, and "chat =host" for a page of the person, which is this host and no other.
     */
    granted: markRaw(new Set()),
    /** Counts the calls of `place`, because a newer one makes an older one void. */
    placing: 0,
    awake: false,
    sleep: 0,
  })
  pages.push(page)
  // An address outside, for example of a tab from last time, waits for a yes in the view that cannot reach it.
  start(page, false)
  if (at.url) go(page, at.url)
  return page
}

/** Makes a view for it, in the place of the one it has. */
function start(page, outside) {
  Object.assign(page, { outside, url: '', loading: false, next: '', late: false, document: 0, back: false, forward: false, wanted: '', parts: [], failed: null, picked: [], pin: null, asking: '', says: null, list: null, stuck: false, shown: false })
  page.drive?.end()
  let open, fail
  const opened = new Promise((done, refuse) => ([open, fail] = [done, refuse]))
  opened.catch(() => {})
  // Whether we draw the page is known before the model can use it.
  let own
  const watched = () => page.shown
  const mine = () => (own ??= page.drawn ? pointerIn(page.drawn.box, watched) : pointerOf((point) => onPage(page.id, { point }), watched))
  const pointer = { glide: (...way) => mine().glide(...way), press: (...at) => mine().press(...at), hide: () => own?.hide() }
  const drive = (page.drive = markRaw(driver((method, params) => devtools(page.id, method, params).catch((error) => {
    // The protocol answers with JSON.
    const why = /"message":"([^"]*)"/.exec(error.message)
    throw why ? Error(why[1]) : error
  }), () => page, opened, pointer)))
  // One after the other, or an older one could take the place of a newer one.
  const before = (page.ready ?? cleared).catch(() => {})
  page.ready = markRaw(before.then(() => within(BIRTH, newPage(page.id, outside, (event) => page.drive === drive && see(page, event)), () => UNBORN)).then(async (isOurs) => {
    if (isOurs) {
      page.drawn ??= markRaw(draw(page))
      page.drawn.begin()
    }
    open()
    await drive.begin()
    if (page.busy) {
      await wake(page)
      await drive.focus()
    }
    if (page.picking) await onPage(page.id, { pick: true })
  }))
  page.ready.catch((error) => {
    fail(error)
    if (page.drive === drive) page.failed = error.message
  })
}

/** For a page that we draw. */
const draw = (page) => drawnPage({
  send(method, params) {
    // The field moves away from under its list.
    if (page.list && params.type === 'mouseWheel') closeList(page)
    onPage(page.id, { input: { method, params } }).catch(() => {})
  },
  ask: (method, params) => devtools(page.id, method, params),
  picture: () => pagePicture(page.id),
  keeps({ type, key }) {
    const isOurs = page.picking && ['Escape', 'ArrowUp', 'ArrowDown'].includes(key)
    if (isOurs && type === 'keydown') press(page, key)
    return isOurs
  },
  left: (back) => (page.tabbed = { back }),
})

/** The person opened a list in a frame, which does not know where in the page it stands. But we know where they pressed. */
function placed({ options, box, at, inside }, pressed) {
  const by = at ?? (inside ? box : null)
  return { options, box: by ? { ...box, x: box.x + pressed.x - by.x, y: box.y + pressed.y - by.y } : box }
}

/** The person chose from the list, or closed it. */
export function closeList(page, number) {
  if (number !== undefined) act(page, { choose: number })
  page.list = null
  page.drawn.focus()
}

/** The person answers a question of the page. */
export function reply(page, yes) {
  const { answer = '' } = page.says
  page.says = null
  page.drawn.focus()
  return attempt(() => page.drive.closeQuestion(yes, answer))
}

/** What happens in the page, as an `Event` of browser.rs. */
function see(page, event) {
  const [name, value] = unpack(event, 1)
  const { drive } = page
  if (name === 'at') {
    const starts = value.next && value.next !== page.next
    const comes = value.document !== page.document
    const ends = !value.loading && page.loading
    Object.assign(page, value)
    if (value.url && page.at.url !== value.url) page.at.url = value.url
    // It went on from here by itself.
    if (value.back) page.ahead = []
    if (!value.loading) nameUrl(value.url, value.title)
    if (starts) Object.assign(page, { wanted: '', note: null, since: Date.now() })
    if (!value.next) page.late = false
    if (comes) {
      page.came++
      // It can go on to another address before the search begins.
      const sought = page.picked.length ? page.picked : page.sought
      Object.assign(page, { parts: [], sought, reopen: page.pin?.id ?? page.reopen, lost: false, picked: [], pin: null, list: null, stuck: false })
      // What a page said while the person used it is not meant for the model once it is gone.
      if (!page.busy) drive.forget()
    }
    // For a page that failed, the reason comes at the end.
    if ((comes && value.failed === null) || ends || (!value.loading && value.url === page.going)) page.going = ''
    // Nothing came, and there is no page before it.
    if (ends && !value.url && !page.wanted && value.failed === null) page.failed = STOPPED
    if (page.picking && !value.next) drive.pick(true).then(() => !page.loading && seek(page)).catch(() => {})
  } else if (name === 'crosses') {
    // It goes on in another view, so its end here is no end.
    page.loading = false
    attempt(() => cross(page, value.url))
  }
  else if (name === 'gone') Object.assign(page, { failed: 'gone', loading: false, next: '', going: '', picking: false, picked: [], pin: null, asking: '', says: null, list: null, stuck: false, shown: false })
  else if (name === 'blocked' && value.page) {
    page.going = ''
    keepFrom(page, value)
  } else if (name === 'blocked' && value.url !== page.wanted) {
    const host = hostOf(value.url)
    if (!page.parts.includes(host)) page.parts.push(host)
    drive.mention(`The page wanted something from ${host}. It is blocked until the user allows it.`)
  } else if (name === 'download') {
    page.note = { name: 'file' }
    drive.mention('The page wanted to save a file. That is not possible here.')
  } else if (name === 'left') page.tabbed = value
  else if (name === 'key') press(page, value)
  else if (name === 'shown') {
    if (value.list) page.list = placed(value.list, page.drawn.pressed())
    else page.drawn.shape(value)
  }
  else if (name === 'devtools') {
    const params = JSON.parse(value.params)
    if (value.method === 'Runtime.bindingCalled') return attempt(() => showPicked(page))
    if (value.method === 'Page.javascriptDialogOpening') {
      page.asking = params.type
      if (page.drawn) page.says = { type: params.type, message: params.message, answer: params.defaultPrompt ?? '' }
      return answer(page, params)
    }
    if (value.method === 'Page.javascriptDialogClosed') {
      // The person wants to stay.
      if (page.asking === 'beforeunload' && !params.result) page.going = ''
      if (page.question) drive.mention(`The page asked the user: "${page.question}". They answered ${params.result ? 'OK' : 'Cancel'}.`)
      page.asking = page.question = ''
      page.says = null
    }
    drive.heard(value.method, params)
  }
}

/** The page may not go to an address, or cannot. */
function keepFrom(page, { url, form }) {
  const { drive } = page
  const host = hostOf(url)
  Object.assign(page, { wanted: '', note: null })
  if (!isWeb(url)) {
    page.note = { name: /^mailto:/i.test(url) ? 'mail' : 'program' }
    drive.mention(`The page wanted to open ${url.slice(0, 200)} in another program. That is not possible here.`)
  } else if (form && isHere(url) === page.outside) {
    // What was filled in would be lost on the way to the other view.
    page.note = { name: 'form', host }
    drive.mention(`The page wanted to send a form to ${url}. Here, forms cannot be sent between pages of this computer and pages outside it, so that address did not get it.`)
  } else {
    Object.assign(page, { wanted: url, form })
    drive.mention(`The page wanted to ${form ? 'send a form' : 'go'} to ${url}. The user has not allowed this address. browser_open asks them.`)
  }
}

/** The person says yes to what the page wanted. */
export async function allowWanted(page) {
  if (!page.form) return go(page, page.wanted, { allow: true })
  await act(page, { allow: page.wanted })
  // What was filled in is still there. If we opened the address, it would arrive empty.
  Object.assign(page, { wanted: '', note: { name: 'formAgain' } })
}

/**
 * Makes the way free for another address. A page in an endless loop would hold up the one after it, because both can run in
 * the same program. So a new view takes its place. Gives the address that was left behind then, or ''.
 */
async function free(page) {
  if (page.loading) {
    // While something is on its way, the page does not answer.
    await onPage(page.id, 'stop')
    await until(() => !page.loading, 1000)
  }
  if (!page.document || page.asking) return ''
  // A page that sleeps does not answer either.
  await wake(page)
  if (!page.stuck && (await page.drive.answers(SILENCE))) return ''
  const { url } = page
  const [before, after] = await visited(page).catch(() => [[], []])
  start(page, page.outside)
  page.past.push(...before.slice(0, -1))
  page.ahead.push(...after.slice(0, -1))
  return url
}

/** Loads the page again, whatever it does. */
export const reload = (page) => attempt(async () => {
  const { url, failed } = page
  if (failed === 'gone') start(page, page.outside)
  // Where the person was before, they need not say yes again.
  if (!url || failed !== null || (await free(page))) await go(page, url || page.at.url, { allow: Boolean(url) })
  else await onPage(page.id, 'reload')
})

export function stop(page) {
  page.asked++
  page.going = ''
  return act(page, 'stop')
}

/** Tells the person when a page on the screen hangs, and when a server lets them wait. */
async function check(page) {
  page.late = Boolean(page.next) && Date.now() - page.since > SLOW
  const isQuiet = () => page.shown && !page.next && !page.asking
  if (!isQuiet()) return
  const { drive } = page
  const answers = await drive.answers(SILENCE)
  if (page.drive === drive && isQuiet()) page.stuck = !answers
}
if (inApp) setInterval(() => pages.forEach(check), PULSE)

/** A question of the page, such as `confirm()`. "Really delete?" is for the person, also if the model has clicked. */
function answer(page, { message, type }) {
  const chooses = type === 'confirm' || type === 'prompt'
  if (page.shown && (chooses || !page.busy)) {
    if (page.busy) page.question = message
    return
  }
  if (chooses) page.drive.mention(`The page asked: "${message}". The user does not see it now, so it was answered with Cancel. Only they can say yes to this.`)
  else if (type === 'alert') page.drive.mention(`The page said: "${message}".`)
  page.drive.closeQuestion(!chooses).catch(() => {})
}

/** Goes to an address. With `allow`, the person has said yes to its host. This computer needs no yes, unless a page asks. */
export async function go(page, url, { allow = false } = {}) {
  // Another part of the open page is there at once, and nothing would tell that it came.
  const going = page.failed === null && isPartOf(url, page.url) ? '' : new URL(url).href
  Object.assign(page, { wanted: '', note: null, going })
  if (!page.url) page.at.url = url
  const turn = ++page.asked
  try {
    // A view that did not come about gets another try.
    await page.ready.catch(() => start(page, page.outside))
    await page.ready
    const left = await free(page)
    if (left) Object.assign(page, { past: [...page.past, left], ahead: [] })
    await page.ready
    if (page.asked !== turn) return
    // What was stopped has cleared it.
    page.going = going
    if (allow || isHere(url)) await onPage(page.id, { allow: url })
    await onPage(page.id, { go: url })
  } catch (error) {
    if (page.asked === turn) Object.assign(page, { failed: error.message, loading: false, going: '' })
  }
}

/** Its next address belongs to the other kind of view. */
async function cross(page, url) {
  const { drive } = page
  const [before] = await visited(page)
  if (page.drive !== drive) return
  page.past.push(...before)
  page.ahead = []
  await move(page, url, !page.outside)
}

/** Addresses that the view of the page can go back to and forward to, each with the open one. The nearest is the last. */
async function visited(page) {
  const { entries, currentIndex } = await within(1000, devtools(page.id, 'Page.getNavigationHistory'), () => UNBORN)
  const urls = entries.map(({ url }) => (url.startsWith('about:blank') ? '' : url))
  return [urls.slice(0, currentIndex + 1), urls.slice(currentIndex).reverse()].map((part) => part.filter(Boolean))
}

/** Goes on in a new view. The pane shows it as soon as it has an address. */
function move(page, url, outside) {
  start(page, outside)
  return go(page, url)
}

async function turn(page, back) {
  const left = await free(page)
  if (left) (back ? page.ahead : page.past).push(left)
  await page.ready
  if (back ? page.back : page.forward) return onPage(page.id, back ? 'back' : 'forward')
  const [before, after] = await visited(page)
  const url = (back ? page.past : page.ahead).pop()
  if (back) page.ahead.push(...after)
  else page.past.push(...before)
  await move(page, url, !isHere(url))
}
export const goBack = (page) => attempt(() => turn(page, true))
export const goForward = (page) => attempt(() => turn(page, false))

export const act = (page, what) => attempt(() => onPage(page.id, what))

/** The person lets the page get what it wanted from outside. */
export async function allowParts(page) {
  for (const host of page.parts) await act(page, { allow: `https://${host}/` })
  page.parts = []
  await reload(page)
}

const same = (a, b) => toRaw(a) === toRaw(b)

/** The page of a tab. */
export function pageOf(at) {
  const page = pages.find((page) => same(page.at, at)) ?? make(at)
  // From now on the layout notices when the address changes, and keeps it.
  page.at = at
  return page
}

/** The pane is gone. The page goes too, unless its tab is only behind another one. */
export function leave(page) {
  if (layout.tabs.some((tab) => same(tab.at, page.at))) return place(page, { box: null })
  pages.splice(pages.indexOf(page), 1)
  dropBoards(page.board)
  page.ready.then(() => onPage(page.id, 'close')).catch(() => {})
}

/** Lays the page over `box` of ours, or takes it away. */
export async function place(page, { box, covered = false }) {
  const turn = ++page.placing
  // What we draw is a part of our own page, so anything can lie over it.
  if (page.drawn) covered = false
  page.covered = Boolean(box && covered)
  // No picture of it can stand in for a page that was not in sight. The card of a tab gives way, because nobody asked for it.
  if (page.covered && !page.shown && !page.picture) hush()
  await page.ready.catch(() => {})
  if (box && !covered) {
    const px = (value) => Math.round(value * devicePixelRatio)
    const [x, y] = [px(box.left), px(box.top)]
    page.shown = true
    await onPage(page.id, { show: { x, y, width: px(box.left + box.width) - x, height: px(box.top + box.height) - y, scale: devicePixelRatio } }).catch(() => {})
    // The picture stays a moment longer, or the pane would flash.
    setTimeout(() => page.placing === turn && (page.picture = ''), 200)
    return
  }
  if (!box) page.picture = ''
  if (!page.shown) return
  if (box) {
    const shot = page.drive.picture().catch(() => '')
    const picture = await Promise.race([shot, new Promise((done) => setTimeout(done, PICTURE, ''))])
    if (page.placing !== turn) return
    page.picture = picture
    // The box for a comment stays open for long, so a late one is better than none.
    if (!picture) shot.then((late) => page.covered && (page.picture ||= late))
  }
  page.shown = false
  await onPage(page.id, { hide: { awake: page.awake } }).catch(() => {})
}

/** Lets a hidden page go on for a while, or it would neither move nor draw. */
async function wake(page) {
  clearTimeout(page.sleep)
  page.awake = true
  page.sleep = setTimeout(() => {
    page.awake = false
    if (!page.shown) onPage(page.id, { hide: { awake: false } }).catch(() => {})
  }, AWAKE)
  if (!page.shown) await onPage(page.id, { hide: { awake: true } })
}

// Picking an element.

/** Begins, or goes on with nothing picked. */
export const startPicking = (page) => setPicking(page, true)
export const stopPicking = (page) => setPicking(page, false)

async function setPicking(page, on) {
  Object.assign(page, { picking: on, picked: [], pin: null, left: 0, sought: [], reopen: '', lost: false })
  boardOn(page).told = ''
  await attempt(async () => {
    await onPage(page.id, { pick: on })
    await page.drive.pick(on, true)
  })
}

/** Where the code of the page probably is: in the folder of the chat that gets the comments. */
export const folderOf = ({ at }) => state.cards[chatFor(at.chat)]?.folder ?? newFolder()
/** The comments on the open page. */
export const boardOn = (page) => boardOf(page.board + page.url.replace(/#.*/, ''))

async function showPicked(page) {
  const { drive } = page
  const { elements, left, at, pin, width, height, found } = await drive.picks()
  // The person may have ended it meanwhile.
  if (!page.picking || page.drive !== drive) return
  // The box for the comment covers the page, and a hidden page would not draw what they press next.
  if (elements.length || pin) await wake(page)
  Object.assign(page, { picked: elements, left, spot: at, pin, width, height, found, lost: false })
  const folder = folderOf(page)
  const thread = pin && boardOn(page).threads.find(({ id }) => id === pin.id)
  page.known = markRaw(Promise.all([
    ...page.picked.map((element, n) => drive.codeOf(n, folder).then((code) => Object.assign(element, code)).catch(() => {})),
    ...(thread ? [drive.codeOf(undefined, folder).catch(() => null).then((code) => moveOn(thread, code))] : []),
  ]))
  await renew(page)
}

/** The code has changed since the comment was made, so its elements stand in other lines now. Of the last one, we know where. */
function moveOn({ picked }, code) {
  // The element may only be out of sight. Then its old place is better than none.
  if (!code) return
  const last = picked.at(-1)
  const old = JSON.stringify(last.written)
  Object.assign(last, code)
  if (JSON.stringify(last.written) !== old) picked.slice(0, -1).forEach((element) => Object.assign(element, { written: null, used: null }))
}

/** Takes a new picture of a page that something of ours covers. */
async function renew(page) {
  if (page.shown || !page.covered) return
  const picture = await within(PICTURE * 4, page.drive.picture(), () => '').catch(() => '')
  if (picture && page.covered) page.picture = picture
}

/** The person presses on the picture, draws an area there, or turns the wheel over it. Places are those of the page. */
export const pressAt = (page, here, more, around) => attempt(() => page.drive.point(here, more, around))
export const rollAt = (page, wheel) => attempt(async () => {
  await wake(page)
  await page.drive.roll(wheel)
  const { elements, pin } = await page.drive.picks()
  elements.forEach(({ box }, n) => page.picked[n] && (page.picked[n].box = box))
  if (page.pin) page.pin = pin
  await renew(page)
})
export const closeBox = (page) => attempt(() => page.drive.clear())
export const holdFor = (page, id) => attempt(() => page.drive.hold(id))
export const showPins = (page, list) => page.drive.pins(list).catch(() => {})

async function seek(page) {
  const board = boardOn(page)
  const { sought, reopen } = page
  const pin = board.threads.some(({ id }) => id === reopen) ? reopen : ''
  Object.assign(page, { sought: [], reopen: '' })
  if (!sought.length && !pin) return
  // The new page has to know the comment first.
  await showPins(page, pinsOf(board))
  page.lost = (await page.drive.seek(sought, pin)) > 0
}

/** Goes on from the last picked element, see drive.js. */
export const step = (page, way) => attempt(() => page.drive.step(way))
/** Opens a comment by its id. */
export const openComment = (page, id) => attempt(() => page.drive.open(id))

function press(page, key) {
  if (key === 'Escape') stopPicking(page)
  else if (page.picked.length) step(page, key === 'ArrowUp' ? 'up' : 'down')
}

// The tools of the model, see engine/src/tools/browser.rs.

/**
 * The pages beside a chat: those opened there, and what the person has in front of them together with it, wherever it came from.
 * First comes what is meant by "the page": one that the person sees, then the one used last. "" is for a chat that begins now.
 */
function pagesOf(chat) {
  const last = used.get(chat)
  const isOnScreen = (page) => page.shown || page.covered
  const rank = (page) => (isOnScreen(page) ? 2 : 0) + (page === last ? 1 : 0)
  return pages.filter((page) => page === last || isBeside(page.at, chat, isOnScreen(page))).reverse().sort((a, b) => rank(b) - rank(a))
}

/** The same as the model hears of them with a message. Of a page it may not read, it only hears the site. */
export const openPages = (chat) => pagesOf(chat).filter((page) => page.url).map((page) => ({ tab: page.tab, address: mayRead(page, chat) ? page.url : siteOf(page.url), seen: page.shown || page.covered }))

/** Brings the page that comes first to the front. Says whether the person sees it now. */
export function bringPage(chat) {
  const [page] = pagesOf(chat)
  if (!page) throw Error('No page is open in the browser. browser_open opens one.')
  return showFor(chat, layout.tabs.find(({ at }) => same(at, page.at))?.at ?? { ...page.at, url: page.url })
}

/** Whether the model may read this page. What the person opened for themselves may hold things that only they should see. */
const mayRead = (page, chat) => !page.url || isHere(page.url) || mayReadHost(page, chat, new URL(page.url).hostname)

function mayReadHost({ granted }, chat, host) {
  return granted.has(`${chat} =${host}`) || [...granted].some((one) => one.startsWith(`${chat} `) && covers(one.slice(chat.length + 1), host))
}

/** What the model may know about pages before it looks at them. Of one that it may not read, that is only the site. */
const listed = (pages, chat) => pages.filter((page) => page.url).map((page) => `tab ${page.tab}: ${mayRead(page, chat) ? page.url.slice(0, 120) : siteOf(page.url)}`)

/** Its address, also while it is still on its way. */
const addressOf = (page) => page.url || page.next || page.going

/** The page that a call is for. Numbers only count on the page that they were read from. */
function pageFor(chat, { tab, number }) {
  const [first, ...others] = pagesOf(chat).filter(addressOf)
  if (!first) throw Error('No page is open. Use browser_open first.')
  if (Number.isInteger(tab)) {
    const wanted = [first, ...others].find((page) => page.tab === tab)
    if (!wanted) throw Error(`There is no tab ${tab}. Open are: ${listed([first, ...others], chat).join(', ')}.`)
    return wanted
  }
  const last = Number.isInteger(number) && used.get(chat)
  if (!last) return first
  if (last !== first && !others.includes(last)) throw Error('The page that this number is from was closed. Nothing was done. Look at the page that is open now.')
  return last
}

/** The page for an address that the model opens. What the person has opened for themselves stays as it is. */
function pageTo(chat, url) {
  const all = pagesOf(chat)
  const open = all.find((page) => page.url === new URL(url).href) ?? all.find((page) => (page.own && page.at.chat === chat) || !(addressOf(page) || page.wanted))
  if (open) return open
  const page = make({ pane: 'browser', chat })
  page.own = true
  showFor(chat, page.at)
  return page
}

const WHY = {
  gone: 'the page crashed',
  nowhere: 'there is no host with this name',
  refused: 'nothing listens there',
  slow: 'its server does not answer',
  broken: 'the connection broke off',
  unsafe: 'its certificate is not valid',
  stopped: 'no page came from there',
  // A refused connection on this computer has no number of its own.
  nothing: 'no web server answers there',
}
/** Words for the model about a page that did not come. */
function complain({ failed }, url) {
  if (failed === null) return
  throw Error(`${url} did not open: ${WHY[failed] ?? (typeof failed === 'string' ? failed : WHY[whyNot(failed)])}. Check the address and whether the server runs.`)
}

const still = (page) => (page.url && page.failed === null ? ' The page before is still open.' : '')

/** Ends the wait for an address, so that the page before can be used again. */
async function giveUp(page, url) {
  await stop(page)
  throw Error(`${url} does not answer, so it was stopped.${still(page)}`)
}

/** Waits for the address that we asked for, and gives the page as the model sees it. `came` is from before we asked. */
async function arrive(page, url, came) {
  await until(() => !page.going, LOADING)
  if (page.going) await giveUp(page, url)
  if (!mayRead(page, page.by)) return ''
  if (page.wanted) throw Error(`This address leads to ${page.wanted}, which the user was not asked about. Open that address if you need it.`)
  if (page.came === came && !isPartOf(url, page.url)) {
    throw Error(`No page came from ${url}.${page.note?.name === 'file' ? ' It is a file to save, which is not possible here.' : ''}${still(page)}`)
  }
  complain(page, url)
  await page.drive.focus()
  await page.drive.settle()
  return page.drive.look()
}

/** The person was asked about the site `allowed`, and nothing else counts as allowed. */
const grant = (page, url, allowed) => Boolean(allowed && allowed === new URL(url).hostname && page.granted.add(`${page.by} ${allowed}`))

async function goFor(page, { url, allowed }) {
  // What happened on the page before says nothing about the new one.
  page.drive.forget()
  const { came } = page
  const allow = grant(page, url, allowed)
  // What the person has filled in there would be lost. A page of this computer can have changed since they opened it.
  if (!page.own && !isHere(url) && page.url === new URL(url).href && page.failed === null) return arrive(page, url, -1)
  await go(page, url, { allow })
  return arrive(page, url, came)
}

/** An action of the model. A click can lead to a page in another view, which the driver of this one does not see. */
async function actFor(page, values, check) {
  const { drive } = page
  let done = ''
  try {
    done = `${await drive.act(values, check)}\n`
    if (values.action === 'scroll') return done + (await drive.look())
    await drive.settle()
    complain(page, page.url)
    return done + (await drive.outcome())
  } catch (error) {
    try {
      if (page.drive !== drive) return `${done}Another page opened:\n${await arrive(page, page.going)}`
      if (page.next) await giveUp(page, page.next)
      complain(page, page.url)
    } catch (other) {
      error = other
    }
    throw Error(done + error.message)
  }
}

/** The words for the model with a picture of the page, by the name that the engine keeps it under. Without one, the words have to do. */
async function pictured(text, page, chat) {
  const { document } = page
  const taken = Promise.resolve().then(() => page.drive.picture())
  const url = await within(SHOT, taken, () => '').catch(() => '')
  // The page can have gone elsewhere since it was read, also to where the model may not look.
  // In words, the number of a card is left out. A picture would show it.
  if (await page.drive.showsSecret().catch(() => true)) return `${text}\n(No picture of this page: what is in one of its fields is only for the user. Looking again does not help. You cannot tell what its pictures show.)`
  if (!url || page.document !== document || !mayRead(page, chat)) return text
  const bytes = Uint8Array.from(atob(url.slice(url.indexOf(',') + 1)), (sign) => sign.charCodeAt(0))
  return pictureFrom(new File([bytes], '', { type: 'image/jpeg' }), SHARP).then(({ name }) => ({ text, pictures: [name] }), () => text)
}

async function run(tool, values, chat, stopped) {
  if (!inApp) throw Error('The browser is only there in the desktop app of Novifex, not in this web page.')
  // Between the question and the yes, the person can bring another tab to the front or close this one.
  const about = tool === 'browser_on' || (tool === 'browser_act' && values.site !== undefined) ? asked.get(chat) : null
  if (about && !pages.includes(about.page)) throw Error('The page that this was for was closed. Nothing was done.')
  const page = tool === 'browser_open' ? pageTo(chat, values.url) : (about?.page ?? pageFor(chat, values))
  if (tool !== 'browser_open' && !page.url) {
    const address = addressOf(page)
    await until(() => page.url || !addressOf(page), LOADING)
    if (!page.url) throw Error(page.wanted ? `The page waits for the user to allow ${hostOf(page.wanted)}.` : `${hostOf(address)} does not answer. The user has opened it, but nothing came yet.`)
  }
  if (tool === 'browser_where') {
    asked.set(chat, { page, document: page.document })
    return JSON.stringify({ site: siteOf(page.url), may: mayRead(page, chat) })
  }
  const refuse = () => {
    if (!mayRead(page, chat)) throw Error(`${siteOf(page.url)} is open now, and the user was not asked whether you may read it. browser_look asks them.`)
  }
  if (page.asking === 'beforeunload') throw Error('The open page asks the user whether to leave it, and waits for the answer. Nothing was done.')
  if (page.asking) throw Error('The page asks the user a question and waits for the answer. Nothing was done.')
  if (tool === 'browser_on') {
    refuse()
    await wake(page)
    return JSON.stringify({ name: await page.drive.nameOf(values), url: page.url })
  }
  used.set(chat, page)
  if (tool === 'browser_act') asked.delete(chat)
  Object.assign(page, { busy: true, by: chat })
  const { document } = page
  /** Whoever gets the whole page in words also sees it. After a small change, the words say enough. */
  const seen = async (text) => {
    const isWhole = tool !== 'browser_act' || values.action === 'scroll' || page.document !== document
    return values.picture && isWhole ? pictured(text, page, chat) : text
  }
  try {
    if (tool === 'browser_open') {
      // Without a view, it gets a new one.
      await wake(page).catch(() => {})
      if (stopped?.aborted) throw Error('The user stopped the work. Nothing was opened.')
      const text = await goFor(page, values)
      refuse()
      return await seen(text)
    }
    await page.ready
    if (tool === 'browser_look' && values.allowed && values.allowed === new URL(page.url).hostname) page.granted.add(`${chat} =${values.allowed}`)
    refuse()
    const check = () => {
      if (stopped?.aborted) throw Error('The user stopped the work. Nothing was done.')
      if (tool !== 'browser_act' || values.site === undefined) return
      if (values.site !== siteOf(page.url) || (about && about.document !== page.document)) throw Error('Another page is open now, so nothing was done. Look at it first.')
    }
    check()
    complain(page, page.url)
    await wake(page)
    await until(() => !page.next, LOADING)
    if (page.next) throw Error(`The user goes to ${page.next}, but it does not answer yet. Nothing was done.`)
    if (!(await page.drive.answers(SILENCE))) throw Error('The page does not answer. A script in it may never end. Open the address again with browser_open.')
    await page.drive.focus()
    check()
    // Half a page would look like the whole one.
    if (tool === 'browser_look' && page.loading) await page.drive.settle()
    const result = await (tool === 'browser_look' ? page.drive.look() : actFor(page, values, check))
    refuse()
    const others = tool === 'browser_look' ? listed(pagesOf(chat).filter((other) => other !== page), chat) : []
    return await seen(others.length ? `${result}\n(Also open: ${others.join(', ')}.)` : result)
  } finally {
    page.busy = false
  }
}

serveTools('browser_', { here: (chat) => pagesOf(chat).length > 0, run })
