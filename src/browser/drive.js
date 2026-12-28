// Reads and uses a page through the DevTools protocol: for the tools of the model, and for picking elements.
import { pinner } from '../comments/pins.js'
import { finder } from '../design/again.js'
import { MOST } from '../design/heard.js'
import { inPage, sourceOf } from './page.js'
import { codeAt, fileName, lineIn, original } from './source.js'

/** Tokens of one look at the page, and of what an action changed. */
const LOOK = 1300
const NEWS = 400
/** A page that loads for longer is shown as far as it is. */
const LOADING = 12_000
/** No call may keep the model waiting for ever, for example when a script of the page hangs. */
const PATIENCE = 15_000
const SILENT = 'The page does not answer. A script in it may never end.'
/** So long the person waits at most until we know the line of code of what they picked. */
const TRACE = 1500
export const UNBORN = 'The browser does not start.'

const KEYS = {
  Enter: [13, '\r'], Tab: [9], Escape: [27], Backspace: [8], Delete: [46], Space: [32, ' ', ' '], Home: [36], End: [35], PageUp: [33], PageDown: [34],
  ArrowLeft: [37], ArrowUp: [38], ArrowRight: [39], ArrowDown: [40],
}
const SHORT = { Esc: 'Escape', Return: 'Enter', Del: 'Delete', Up: 'ArrowUp', Down: 'ArrowDown', Left: 'ArrowLeft', Right: 'ArrowRight', ' ': 'Space' }
const MODIFIERS = { alt: 1, control: 2, ctrl: 2, meta: 4, shift: 8 }

/** "Control+a" → what Input.dispatchKeyEvent needs, or null for a key that does not exist. */
export function keyOf(text) {
  const parts = text === '+' ? ['+'] : text.split('+').map((part) => part.trim())
  const typed = parts.pop()
  const modifiers = parts.reduce((sum, part) => sum | (MODIFIERS[part.toLowerCase()] ?? NaN), 0)
  if (parts.some((part) => !(part.toLowerCase() in MODIFIERS))) return null
  const name = SHORT[typed] ?? Object.keys(KEYS).find((key) => key.toLowerCase() === typed.toLowerCase()) ?? typed
  // With Control or Alt held, a key is a command and writes nothing.
  const writes = !(modifiers & ~MODIFIERS.shift)
  if (KEYS[name]) {
    const [code, letter, key = name] = KEYS[name]
    return { key, code: name, windowsVirtualKeyCode: code, modifiers, ...(letter && writes ? { text: letter } : {}) }
  }
  if ([...name].length !== 1) return null
  const code = /[a-z\d]/i.test(name) ? name.toUpperCase().charCodeAt(0) : 0
  return { key: name, windowsVirtualKeyCode: code, modifiers, ...(writes ? { text: name } : {}) }
}

/** What we put into every page. It is there before anything of the page itself, see page.js. */
const OURS = `globalThis.novifex ??= (${inPage})(${MOST}, ${finder}, ${pinner})`

/** Fails with the words of `why` if the work takes longer than `ms`. While `waits()` is true, there is no hurry. */
export function within(ms, work, why, waits = () => false) {
  let timer
  const late = new Promise((_, refuse) => {
    const wait = () => (timer = setTimeout(() => (waits() ? wait() : refuse(Error(why()))), ms))
    wait()
  })
  return Promise.race([work, late]).finally(() => clearTimeout(timer))
}

/**
 * `send(method, params)` calls the DevTools protocol and resolves with the answer as an object. `now()` gives { loading,
 * next, asking }: whether the page still loads, the address that is on its way, and whether it waits for an answer of the
 * person. The owner passes events on to `heard`, and
 * things that happened around the page to `mention`. Nothing is sent before `opened`, or the view that was there before would
 * get what is meant for the new one. `pointer` shows the person where the model presses.
 */
export function driver(sendNow, now, opened = Promise.resolve(), pointer = null) {
  const send = (method, params) => opened.then(() => sendNow(method, params))
  /** For the model: what went wrong or happened since it was last told something. */
  let errors = []
  let mentions = []
  let last = 0
  let document = ''
  let begun = null

  let end
  const ended = new Promise((_, refuse) => (end = () => refuse(Error('Another page took its place.'))))
  ended.catch(() => {})

  // While the next page is on its way, the open one does not answer either.
  const silence = () => (now().next ? `${now().next} does not answer.` : SILENT)
  const call = (method, params) => within(PATIENCE, Promise.race([send(method, params), ended]), silence, () => now().asking)

  let sign = null
  /** Whether the page does anything within `ms`. */
  function answers(ms) {
    // Those who ask meanwhile wait for the same sign.
    sign ??= send('Runtime.evaluate', { expression: '0' }).catch(() => {}).finally(() => (sign = null))
    return within(ms, sign.then(() => true), silence).catch(() => false)
  }

  async function begin() {
    begun ??= (async () => {
      for (const domain of ['Page', 'DOM', 'Runtime', 'Log']) await call(`${domain}.enable`)
      // Only our world gets this function, so no page can call it.
      await call('Runtime.addBinding', { name: 'novifexPicked', executionContextName: 'novifex' })
      await call('Page.addScriptToEvaluateOnNewDocument', { source: OURS, worldName: 'novifex', runImmediately: true })
    })()
    return begun
  }

  /** Our own world in the page that is open now. The same page always gives the same world. */
  async function world() {
    await begin()
    const { frameTree } = await call('Page.getFrameTree')
    const { executionContextId } = await call('Page.createIsolatedWorld', { frameId: frameTree.frame.id, worldName: 'novifex' })
    return { id: executionContextId, document: frameTree.frame.loaderId }
  }

  async function evaluate(expression, { byValue = true, tries = 3 } = {}) {
    const { id } = await world()
    const run = async (code) => {
      const { result, exceptionDetails } = await call('Runtime.evaluate', { expression: code, contextId: id, awaitPromise: true, returnByValue: byValue })
      if (exceptionDetails) throw Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
      return result
    }
    try {
      const result = await run(expression).catch(async (error) => {
        // A page can come back as it was before `begin`, so without our code.
        if (!/^ReferenceError: novifex is not defined/.test(error.message)) throw error
        await run(`${OURS}; 0`)
        return run(expression)
      })
      return byValue ? result.value : result.objectId
    } catch (error) {
      // The page went to another address in between, and our world with it.
      if (tries > 1 && /context|navigated|Inspected target/i.test(error.message)) return evaluate(expression, { byValue, tries: tries - 1 })
      throw error
    }
  }

  /** Until the page stands still. */
  async function settle() {
    await evaluate('novifex.settle(300, 2500)')
    if (!now().loading) return
    for (const end = Date.now() + LOADING; now().loading && Date.now() < end; ) await new Promise((done) => setTimeout(done, 100))
    if (now().next) throw Error(silence())
    if (now().loading) mentions.push('The page is still loading.')
    await evaluate('novifex.settle(300, 2500)')
  }

  /** What the model should know besides the page itself. Each thing is said once. */
  function more() {
    const out = [...mentions]
    const kinds = new Map()
    for (const text of errors) kinds.set(text, (kinds.get(text) ?? 0) + 1)
    if (kinds.size) out.push('Errors in the console:', ...[...kinds].slice(-5).map(([text, count]) => `- ${text}${count > 1 ? ` (${count} times)` : ''}`))
    if (kinds.size > 5) out.push(`- and ${kinds.size - 5} other errors before these`)
    errors = []
    mentions = []
    return out
  }

  async function look() {
    const seen = await evaluate(`novifex.look(${last}, ${LOOK})`)
    last = seen.last
    document = (await world()).document
    return [...seen.lines, ...(seen.lines.length > 1 ? [] : ['(The page is empty.)']), ...more()].join('\n')
  }

  /** What the last action did to the page, once it stands still. */
  async function outcome() {
    if ((await world()).document !== document) return `Another page opened:\n${await look()}`
    const { lines, more: rest, last: number } = await evaluate(`novifex.news(${NEWS})`)
    last = number
    const changed = lines.length ? ['New on the page:', ...lines, ...(rest ? ['(And more. Look at the page to see it.)'] : [])] : ['No text or control on the page changed.']
    return [...changed, ...more()].join('\n')
  }

  const mouse = (type, at, more = {}) => call('Input.dispatchMouseEvent', { type, x: at.x, y: at.y, ...more })

  const middle = async () => {
    const { cssVisualViewport: view } = await call('Page.getLayoutMetrics')
    return { x: view.clientWidth / 2, y: view.clientHeight / 2 }
  }

  /** Brings the pointer there, see pointer.js. The work may have been stopped on the way: then `check` fails. */
  async function glide(to, check) {
    if (!pointer) return false
    const scale = await evaluate('devicePixelRatio')
    const took = await pointer.glide(to, scale, middle)
    if (took) check()
    return took
  }

  /**
   * Brings the pointer to a control and gives its place. The page hears only of the end of the way, or menus that open under
   * the mouse on the way could cover what is meant.
   */
  async function reach(number, at, check) {
    // Meanwhile the page can have moved, or something can have come over it.
    return (await glide(at, check)) ? aim(number) : at
  }

  async function press(number, to, check) {
    const at = await reach(number, to, check)
    if (pointer) await pointer.press(at, await evaluate('devicePixelRatio'))
    check()
    await mouse('mouseMoved', at)
    await mouse('mousePressed', at, { button: 'left', buttons: 1, clickCount: 1 })
    await mouse('mouseReleased', at, { button: 'left', clickCount: 1 })
  }

  async function key(of) {
    await call('Input.dispatchKeyEvent', { type: of.text ? 'keyDown' : 'rawKeyDown', ...of })
    const { text, ...up } = of
    await call('Input.dispatchKeyEvent', { type: 'keyUp', ...up })
  }

  /** The place of a numbered control. Fails with words for the model rather than hitting something else. */
  async function aim(number) {
    if (number > last) throw Error(`There is no number ${number}. Look at the page and use a number from there.`)
    const at = await evaluate(`novifex.aim(${number})`)
    const nothing = 'Nothing was done.'
    if (at.why === 'gone') throw Error(`Number ${number} is no longer on the page: it changed since you looked. ${nothing} Look again.`)
    if (at.why === 'changed') throw Error(`Number ${number} is now ${at.now}: the page changed since you looked. ${nothing} Look again.`)
    if (at.why === 'hidden') throw Error(`Number ${number} (${at.now}) cannot be seen now. ${nothing} Something else may have to be opened first.`)
    if (at.why === 'covered') throw Error(`Something lies over number ${number} (${at.now})${at.by ? `: ${at.by}` : ''}. ${nothing} Close that first, or look again.`)
    if (at.disabled) throw Error(`Number ${number} (${at.now}) is disabled. ${nothing}`)
    return at
  }

  /** The person was asked about this element, so an action with the same selector uses no other. */
  let meant = null
  /** The number of what an action is for, or null for the page. */
  async function numberOf({ number, selector }) {
    if (!selector) return number
    if (meant?.selector === selector) return meant.number
    const found = await evaluate(`novifex.numberFor(${JSON.stringify(selector)})`)
    if (!found.number) throw Error(`This selector fits ${found.count || 'no'} elements of the open page. Nothing was done. Look at the page and use a number.`)
    last = found.last
    return found.number
  }

  /** The words of what an action would use, for the question to the person. It fails like the action itself would. */
  async function nameOf({ number: given, selector }) {
    meant = null
    const number = await numberOf({ number: given, selector })
    if (selector) meant = { selector, number }
    return number === null ? evaluate('novifex.keyedName()') : (await aim(number)).name
  }

  const actions = {
    async click(number, _text, check) {
      const at = await aim(number)
      if (at.kind === 'select') throw Error(`Number ${number} is a list. Use the action select with the text of one of: ${at.options.slice(0, 30).join(' | ')}`)
      if (at.type === 'file') throw Error('Only the person can choose files.')
      await press(number, at, check)
      return `Clicked ${at.now}.`
    },
    /** For what shows only while the mouse is there. */
    async hover(number, _text, check) {
      const at = await reach(number, await aim(number), check)
      await mouse('mouseMoved', at)
      return `The mouse is over ${at.now}.`
    },
    async type(number, text, check) {
      const at = await aim(number)
      if (at.kind === 'select') return actions.select(number, text, check)
      if (/^(date|time|datetime-local|month|week|color|range)$/.test(at.type)) {
        if (!(await evaluate(`novifex.set(${number}, ${JSON.stringify(text)})`))) throw Error(`This ${at.type} field did not take "${text}". Dates look like 2026-01-31 and times like 09:30.`)
        return `Set ${at.now} to "${text}".`
      }
      await press(number, at, check)
      if (!(await evaluate(`novifex.focused(${number})`))) throw Error(`Number ${number} (${at.now}) does not take text.`)
      await key(keyOf('Control+a'))
      if (text) await call('Input.insertText', { text })
      else await key(keyOf('Delete'))
      return `Typed into ${at.now}.`
    },
    async press(number, text, check) {
      const of = keyOf(text)
      if (!of) throw Error(`There is no key "${text}". Keys are for example Enter, Escape, Tab, ArrowDown, Control+a.`)
      const at = number === null ? null : await aim(number)
      if (at && !(await evaluate(`novifex.focused(${number})`))) await press(number, at, check)
      await key(of)
      return at ? `Pressed ${text} in ${at.now}.` : `Pressed ${text}.`
    },
    async scroll(number, text, check) {
      const { cssVisualViewport: view } = await call('Page.getLayoutMetrics')
      const up = /up/i.test(text)
      const at = number === null ? { x: view.clientWidth / 2, y: view.clientHeight / 2 } : await aim(number)
      await glide(at, check)
      await mouse('mouseWheel', at, { deltaX: 0, deltaY: (up ? -0.8 : 0.8) * view.clientHeight })
      // Scrolling is smooth and changes nothing that the page itself would notice.
      await new Promise((done) => setTimeout(done, 400))
      return `Scrolled ${up ? 'up' : 'down'}.`
    },
    async select(number, text) {
      const at = await aim(number)
      if (at.kind !== 'select') throw Error(`Number ${number} (${at.now}) is no plain list. Click it, look, and click the choice.`)
      if (!(await evaluate(`novifex.set(${number}, ${JSON.stringify(text)})`))) throw Error(`The list has no "${text}". It has: ${at.options.slice(0, 30).join(' | ')}`)
      return `Chose "${text}" in ${at.now}.`
    },
  }

  let picking = false

  /**
   * One action of the model, checked by engine/src/tools/browser.rs. Resolves with what it did, in words. `check` fails if it
   * may not go on.
   */
  async function act({ action, text, ...what }, check = () => {}) {
    // The model must not open windows of the system in front of the person.
    await call('Page.setInterceptFileChooserDialog', { enabled: true })
    // While the person picks, a click of the model would be taken for theirs.
    if (picking) await evaluate('novifex.rest(true)')
    try {
      const number = await numberOf(what)
      meant = null
      return await actions[action](number, text, check)
    } finally {
      // Nobody has to wait for these. After a click, the next page may be on its way.
      if (picking) evaluate('novifex.rest(false)').catch(() => {})
      call('Page.setInterceptFileChooserDialog', { enabled: false }).catch(() => {})
    }
  }

  // Picking. The page's own scripts see neither the mouse nor the choice, and cannot send one. All they could find is a
  // box that lies over the page.

  /** Goes on where it was, unless it is `fresh`. */
  async function pick(on, fresh = false) {
    picking = on
    await begin()
    await evaluate(`novifex.setPicking(${on}, ${fresh})`)
  }

  /** The place in the written code for one that `sourceOf` found: { file, line, code }, or null. */
  async function placeOf(found, { server, folder }) {
    const { file, line, built, element } = found
    const known = { file: fileName(file, { folder }), line, code: '' }
    const [, url, row, column] = /^(.*):(\d+):(\d+)$/.exec(built) ?? []
    // Only a server for developers has these files. The page may ask it for them, too.
    const wanted = url || (known.file && !line && server && `${server}@fs/${file.replace(/\\/g, '/').replace(/^\//, '')}`)
    const text = /^https?:/.test(wanted) ? await within(TRACE, evaluate(`novifex.mapOf(${JSON.stringify(wanted)})`), silence).catch(() => '') : ''
    const map = text && JSON.parse(text)
    if (map && url) {
      const place = original(map, Number(row), Number(column))
      return place && { file: fileName(place.file, { folder, built: url }), line: place.line, code: codeAt(place.text, place.line) }
    }
    if (map) {
      const template = map.sourcesContent?.[0] ?? ''
      const at = lineIn(template, element)
      return { ...known, line: at, code: codeAt(template, at) }
    }
    return url ? { ...known, file: fileName(url, { folder, built: url }) } : known
  }

  /** The code that a picked element came from: { written, used, names }, each only if it is known. `folder` is where it may be. */
  async function codeOf(n, folder) {
    const objectId = await evaluate(`novifex.pickedAt(${n ?? ''})`, { byValue: false })
    const { backendNodeId } = (await call('DOM.describeNode', { objectId })).node
    const theirs = await call('DOM.resolveNode', { backendNodeId })
    const { result } = await call('Runtime.callFunctionOn', { objectId: theirs.object.objectId, functionDeclaration: String(sourceOf), returnByValue: true })
    const { server, names } = result.value
    const [written, used] = await Promise.all([result.value.written, result.value.used].map((found) => found && placeOf(found, { server, folder }).catch(() => null)))
    return { names, written: written?.file ? written : null, used: used?.file ? used : null }
  }

  /**
   * What the person has picked: { elements, left, at, pin, width, height, found }, as our page shows it. `at` is where they
   * pressed in the last element, `pin` the comment whose pin they pressed, `width` and `height` those of the page, and
   * `found` whether that came from `seek` and not from the person.
   */
  const picks = () => evaluate('novifex.picks()')

  /** While something of ours lies over the page, it is told where they press and turn the wheel. */
  const point = (here, more, around) => evaluate(`novifex.choose(${JSON.stringify(here)}, ${more}, ${JSON.stringify(around)})`)
  const roll = (wheel) => evaluate(`novifex.roll(${JSON.stringify(wheel)})`)
  const clear = () => evaluate('novifex.pick([])')

  /** What was picked last belongs to a comment now. */
  const hold = (id) => evaluate(`novifex.hold(${JSON.stringify(id)})`)
  /** The pins of the comments, as in ../comments/pins.js. */
  const pins = (list) => evaluate(`novifex.setPins(${JSON.stringify(list)})`)

  /** Goes "up" to the element around the last one, back "down", or "left" and "right" to the ones next to it. */
  const step = (way) => evaluate(`novifex.step(${JSON.stringify(way)})`)
  /** Opens a comment by its id. */
  const open = (id) => evaluate(`novifex.open(${JSON.stringify(id)})`)

  /** Picks again what was picked before the page came anew: elements as in `picks`, or a comment. Gives how many are gone. */
  const seek = (olds, pin) => evaluate(`novifex.seek(${JSON.stringify(olds.map(({ selector, tag, text, row }) => ({ selector, tag, text, row })))}, ${JSON.stringify(pin)})`)

  const short = (text) => String(text ?? '').replace(/\s+/g, ' ').trim().slice(0, 240)

  /** An event of the protocol. */
  function heard(method, params) {
    if (method === 'Runtime.exceptionThrown') errors.push(short(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text))
    if (method === 'Runtime.consoleAPICalled' && params.type === 'error') errors.push(short(params.args.map((arg) => arg.value ?? arg.description ?? '').join(' ')))
    if (method === 'Page.fileChooserOpened') mentions.push('The page asked for a file. Only the user can choose files.')
    if (method === 'Log.entryAdded' && params.entry.level === 'error') errors.push(short(`${params.entry.text} ${params.entry.url ?? ''}`))
    errors = errors.slice(-50)
  }

  return {
    begin,
    answers,
    look,
    act,
    outcome,
    pick,
    picks,
    codeOf,
    point,
    roll,
    clear,
    hold,
    pins,
    step,
    open,
    seek,
    nameOf,
    heard,
    settle,
    /** The page is no longer there, so nobody has to wait for its answers. */
    end,
    forget() {
      errors = []
      mentions = []
    },
    mention: (text) => mentions.includes(text) || mentions.push(text),
    /** Pages act as if they had the focus, so that menus stay open while the person works in another window. */
    focus: () => call('Emulation.setFocusEmulationEnabled', { enabled: true }),
    closeQuestion: (yes, promptText = '') => call('Page.handleJavaScriptDialog', { accept: yes, promptText }),
    showsSecret: () => evaluate('novifex.showsSecret()'),
    /** A picture of the page as it is now, for the moments when it cannot be shown itself. */
    picture: () => send('Page.captureScreenshot', { format: 'jpeg', quality: 80 }).then(({ data }) => `data:image/jpeg;base64,${data}`),
    /** Once the model is done with the page. */
    unpoint: () => pointer?.hide(),
  }
}
