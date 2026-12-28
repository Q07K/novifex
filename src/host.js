// What only the desktop app can do. In an ordinary browser ("npm run dev") there are simple stand-ins.
import { Channel, invoke } from '@tauri-apps/api/core'
import { nameOf } from './terminal/names.js'

export const inApp = '__TAURI_INTERNALS__' in window

// In a browser, the windows of the app reach each other through this channel. Each has its name as its label.
const label = inApp ? '' : (window.name ||= crypto.randomUUID())
const others = inApp ? null : new BroadcastChannel('novifex-windows')
const say = (to, what) => others.postMessage({ to, from: label, ...what })

let listener
/** Calls `see` with every line of the engine, and with lines about windows. */
export async function watch(see) {
  listener = see
  if (inApp) {
    const lines = new Channel()
    lines.onmessage = (line) => see(JSON.parse(line))
    return invoke('watch', { lines })
  }
  others.addEventListener('message', ({ data: { to, from, message, point } }) => {
    if (to === label && message) see({ window: { from, message } })
    if (!point) return
    const at = { x: point.x - window.screenX - (window.outerWidth - innerWidth) / 2, y: point.y - window.screenY - (window.outerHeight - innerHeight) }
    if (at.x >= 0 && at.y >= 0 && at.x < innerWidth && at.y < innerHeight) say(from, { found: at })
  })
  const source = new EventSource('/engine/notes')
  source.onmessage = (event) => see(JSON.parse(event.data))
  return new Promise((done) => (source.onopen = done))
}

/** Gives the engine one order. Fails only if the engine cannot be reached. */
export async function tell(order) {
  if (inApp) return invoke('tell', { order: JSON.stringify(order) })
  const answer = await fetch('/engine/orders', { method: 'POST', headers: { 'x-novifex': '1' }, body: JSON.stringify(order) })
  if (!answer.ok) throw Error('The engine cannot be reached.')
}

/** The path of a folder, or null. */
export const pickFolder = () => (inApp ? invoke('pick_folder') : Promise.resolve(window.prompt('Folder')))

/** Opens a web address in the person's browser, or shows an existing file in the Explorer. */
export const openOutside = (target) => (inApp ? invoke('open_outside', { target }) : void window.open(target, '_blank', 'noopener'))

/** Blinks in the taskbar if the window is not in front. */
export const callAttention = () => (inApp ? invoke('call_attention') : undefined)

/**
 * `page` is what comes after index.html, for example "?at=...". Without one, it is the first window, which may be open
 * already. `place` is {x, y, width, height} in physical pixels.
 * Gives the label of the new window. It hears `passOn` as soon as its page has loaded.
 */
export async function newWindow(page, place = null) {
  if (inApp) return invoke('new_window', { page, place })
  if (!page && window.opener?.closed === false) return window.opener.name
  const name = crypto.randomUUID()
  window.open(page || '/', name, `popup,width=${place?.width ?? 900},height=${place?.height ?? 700},left=${place?.x ?? 100},top=${place?.y ?? 100}`)
  return name
}

/** What a window that was torn off shows after the next start, written like `page` above. Empty: it does not come back. */
export const keepPage = async (page) => (inApp ? invoke('keep_page', { page }) : undefined)

/**
 * Where the mouse is, in physical pixels, and what is there: {x, y, scale, window}. `window` is {label, x, y} if another
 * window of the app is under the mouse, with the place inside its page, or null. If `late` is set, that is only known once
 * the button is up. A page only knows logical pixels, and these are not reliable across screens with different scales. So
 * the app looks for itself, and `screenX` and `screenY` are only used in a browser.
 */
export async function windowAt(screenX, screenY) {
  // The app itself only takes them in tests.
  if (inApp) return invoke('window_at', { x: screenX, y: screenY })
  const found = new Promise((done) => {
    const hear = ({ data }) => data.to === label && data.found && done({ label: data.from, ...data.found })
    others.addEventListener('message', hear)
    setTimeout(() => (others.removeEventListener('message', hear), done(null)), 60)
  })
  say('', { point: { x: screenX, y: screenY } })
  return { x: screenX, y: screenY, scale: 1, window: await found }
}

/** Whether something can hang at the mouse outside of the window. So far only Windows does that, see src-tauri/src/leaving.rs. */
export const hangs = inApp && navigator.userAgent.includes('Windows')
/** Takes a picture of this window as it is now. */
export const leavingTake = () => invoke('leaving_take')
/** `bytes` is what stands above the page in the new window, as `leaving_show` there wants it. */
export const leavingShow = (bytes) => invoke('leaving_show', bytes)
/** `order` is an `Order` there: { away: true }, { grow: place } or 'end'. */
export const leavingDo = (order) => invoke('leaving_do', { order })

/** Another window gets it as the event "window" with {from, message}. */
export const passOn = async (to, message) => (inApp ? invoke('pass_on', { to, message: JSON.stringify(message) }) : say(to, { message: JSON.stringify(message) }))
/** Closes this window as its X does: the event "close" of engine.js comes, and layout/Closing.vue does the rest. */
export const closeWindow = async () => (inApp ? invoke('close_window') : listener({ window: { close: { last: !window.opener } } }))
/** What a title bar does: 'drag', 'menu', 'minimize', 'maximize' (or back) and 'close'. */
export const windowDo = (act) => invoke('window_do', { act })
/** Says how many physical pixels one of the page has. Gives the look of the buttons, see layout/frame.js. */
export const windowFrame = (scale) => invoke('window_frame', { scale })
/** Saves what is left when the window closes. Answers true, or the names of what could not be saved, for the person. */
export const beforeClose = new Set()
/**
 * Answers the event "close". Without it, the window closes by itself after a moment. While the page is `saving` it gets
 * half a minute. Otherwise the window stays open until the person has decided.
 */
export const closeHeard = async (saving) => (inApp ? invoke('close_heard', { saving }) : undefined)
/** Closes the window without saving or asking. Only for layout/Closing.vue. */
export const closeNow = async () => (inApp ? invoke('close_now') : window.close())

// Pages of the browser inside the app, see src-tauri/src/browser.rs. `id` is a name that this window gives to a page.
const order = (name, values) => invoke(name, values).catch((why) => {
  throw Error(why)
})
/**
 * Makes an empty page that nobody sees yet, for addresses `outside` this computer or for those on it. It takes the place
 * of one with the same name. `see` gets its events. Says whether we have to draw it, see `pagePicture`.
 */
export function newPage(id, outside, see) {
  const events = new Channel()
  events.onmessage = see
  return order('browser_new', { id, outside, see: events })
}
/** `act` is an `Act` of browser.rs, for example { go: 'http://localhost:3000/' }. */
export const onPage = (id, act) => order('browser_do', { id, act })
/** Waits for the next picture of a page that we draw, and gives the bytes of a JPEG file. */
export const pagePicture = (id) => order('browser_picture', { id })
/** One call of the DevTools protocol. */
export const devtools = async (id, method, params = {}) => JSON.parse(await order('browser_devtools', { id, method, params: JSON.stringify(params) }))
/** Closes what this window had open before it was loaded again. */
export const clearPages = () => order('browser_clear')
/** Addresses of this computer that answer with a web page: [{url, title}]. */
export const readyPages = (ports) => (inApp ? order('browser_ready', { ports }) : Promise.resolve([]))

// Terminals, see src-tauri/src/terminal.rs. `id` is the name that its tab gives to a terminal. It goes on while the tab
// is hidden, moves to another window or loads again.
const shellName = (id) => nameOf(id, navigator.userAgent.includes('Windows'))
/** What the person can choose from, the best one first: [{id, name}]. Empty outside the app, where there are no terminals. */
export const shells = async () => (inApp ? (await order('terminal_shells')).map((id) => ({ id, name: shellName(id) })) : [])
/**
 * Starts a shell in `folder`, or takes up the one with this id again and gives what it has printed since byte `from`.
 * `bytes` gets a Uint8Array, `state` gets { busy: true } or { ended: code, at }, where `at` is the number of bytes until then.
 * Answers { shell, name, from, until, again, columns, rows, build }. The bytes `from` to `until` were printed before, for
 * the size in `columns` and `rows`. `build` is the number of this Windows.
 */
export async function openTerminal({ id, folder, shell = '', columns, rows, from = 0 }, { bytes, state }) {
  await ending.get(id)
  const output = new Channel()
  output.onmessage = (part) => bytes(new Uint8Array(part))
  const events = new Channel()
  events.onmessage = state
  const starts = order('terminal_open', { id, folder, shell, columns, rows, from, output, events })
  starting.set(id, starts)
  const opened = await starts.finally(() => starting.delete(id))
  return { ...opened, name: shellName(opened.shell) }
}
/** A shell takes a moment to start, and closing its tab must not come before that. The same the other way round. By id. */
const [starting, ending] = [new Map(), new Map()]
/** What the person typed or pasted. It runs like any other command of theirs, so nothing else may come here. */
export const typeInto = (id, text) => order('terminal_type', { id, text })
export const resizeTerminal = (id, columns, rows) => order('terminal_resize', { id, columns, rows })
/** How many bytes the screen has drawn since the shell began. A program that prints much faster waits. */
export const seenOf = (id, bytes) => order('terminal_seen', { id, bytes })
/** Whether this window has a shell with this id. */
export const hasTerminal = async (id) => inApp && order('terminal_is_there', { id })
/** Ends the shell and all that it started. */
export async function closeTerminal(id) {
  if (!inApp) return
  await starting.get(id)?.catch(() => {})
  const ends = order('terminal_close', { id })
  ending.set(id, ends.catch(() => {}))
  await ends.finally(() => ending.delete(id))
}
/** The names of the programs in it besides the shell, for example ["node.exe"]. */
export const programsIn = async (id) => (inApp ? order('terminal_programs', { id }) : [])
/** The text that the person copied, for pasting with a key of ours. */
export const clipboardText = () => (inApp ? order('clipboard_text') : navigator.clipboard.readText())
