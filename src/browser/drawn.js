// A page that the app draws itself, as on macOS and Linux, see src-tauri/src/browser/chromium.rs. A browser without a window
// sends pictures of it, and gets what the person does on them. On Windows, pages do all of this by themselves.

const BUTTONS = ['left', 'middle', 'right', 'back', 'forward']
/** A line of a mouse that counts in lines, in pixels. */
const LINE = 40
/** What the keys of a menu do on a Mac. There, the browser does not know it from the keys alone. */
const COMMANDS = { a: 'selectAll', c: 'copy', x: 'cut', z: 'undo', Z: 'redo' }

/** WebKitGTK has no name for this key while Shift is held. */
const isTab = ({ key, code }) => key === 'Tab' || code === 'Tab'
/** Whether the Tab key is moving through our page right now. */
let tabs = false
globalThis.addEventListener?.('keydown', (event) => {
  if (!isTab(event)) return
  tabs = true
  setTimeout(() => (tabs = false))
}, true)

/** What an event had held, as the DevTools protocol counts it. */
export const heldIn = ({ altKey, ctrlKey, metaKey, shiftKey }) => (altKey ? 1 : 0) + (ctrlKey ? 2 : 0) + (metaKey ? 4 : 0) + (shiftKey ? 8 : 0)

/** A key that the person pressed, as Input.dispatchKeyEvent wants it. */
export function keyFrom(event, isMac = false) {
  const { type, key, code, keyCode, location, repeat, altKey, ctrlKey, metaKey } = event
  const isCommand = !event.getModifierState?.('AltGraph') && (ctrlKey || metaKey || (altKey && !isMac))
  const text = isCommand ? '' : key === 'Enter' ? '\r' : [...key].length === 1 ? key : ''
  const all = { key, code, windowsVirtualKeyCode: keyCode, location, modifiers: heldIn(event) }
  if (type === 'keyup') return { type: 'keyUp', ...all }
  const command = isMac && metaKey && COMMANDS[key]
  return { type: text ? 'keyDown' : 'rawKeyDown', ...all, autoRepeat: repeat, ...(text && { text }), ...(command && { commands: [command] }) }
}

/**
 * `send(method, params)` gives input to the page, `ask(method, params)` calls the DevTools protocol, and `picture()` waits
 * for the next picture. `keeps(key)` takes a key that is not for the page. `left(back)`: the Tab key went past its end.
 */
export function drawnPage({ send, ask, picture, keeps, left, isMac = /Mac/.test(navigator.platform) }) {
  const box = document.createElement('div')
  const canvas = document.createElement('canvas')
  // Only a field gets the letters that somebody puts together from several keys.
  const field = document.createElement('textarea')
  box.className = 'drawn-page'
  box.append(canvas, field)
  Object.assign(field, { autocapitalize: 'off', autocomplete: 'off', spellcheck: false })
  const pen = canvas.getContext('2d', { alpha: false })
  const value = async (expression) => (await ask('Runtime.evaluate', { expression, returnByValue: true })).result.value

  // Pictures

  /** Draws all that come, until the page ends. The browser makes the next one only after this one was fetched. */
  async function begin() {
    try {
      for (;;) {
        const data = await picture()
        const image = await createImageBitmap(new Blob([data], { type: 'image/jpeg' }))
        const { width, height } = image
        if (canvas.width !== width || canvas.height !== height) {
          Object.assign(canvas, { width, height })
          Object.assign(canvas.style, { width: `${width / devicePixelRatio}px`, height: `${height / devicePixelRatio}px` })
        }
        pen.drawImage(image, 0, 0)
        image.close()
      }
    } catch {
      // Another page took its place, or it was closed.
    }
  }

  // The mouse

  let pressed = { x: 0, y: 0 }
  const focus = () => field.focus({ preventScroll: true })
  const placeOf = ({ clientX, clientY }) => {
    const { left, top } = box.getBoundingClientRect()
    return { x: clientX - left, y: clientY - top }
  }
  const mouse = (type, event, more) => send('Input.dispatchMouseEvent', { type, ...placeOf(event), modifiers: heldIn(event), buttons: event.buttons, ...more })

  // There can be many of these between two pictures. Then the last place counts, and all that the wheel turned.
  let moved = null
  let rolled = null
  let next = 0
  function flush() {
    cancelAnimationFrame(next)
    next = 0
    if (moved) mouse('mouseMoved', moved, { button: BUTTONS[[1, 4, 2].findIndex((held) => moved.buttons & held)] ?? 'none' })
    if (rolled) mouse('mouseWheel', rolled.event, { deltaX: rolled.x, deltaY: rolled.y })
    moved = rolled = null
  }
  const soon = () => (next ||= requestAnimationFrame(flush))

  function move(event) {
    moved = event
    soon()
  }
  function release(event) {
    flush()
    mouse('mouseReleased', event, { button: BUTTONS[event.button], clickCount: event.detail || 1 })
    if (event.buttons) return
    removeEventListener('mousemove', move, true)
    removeEventListener('mouseup', release, true)
  }
  box.addEventListener('mousedown', (event) => {
    event.preventDefault()
    flush()
    pressed = placeOf(event)
    focus()
    // What the system shows for the letters stands near the field.
    Object.assign(field.style, { left: `${pressed.x}px`, top: `${pressed.y}px` })
    mouse('mousePressed', event, { button: BUTTONS[event.button], clickCount: event.detail || 1 })
    // It may be let go anywhere.
    addEventListener('mousemove', move, true)
    addEventListener('mouseup', release, true)
  })
  box.addEventListener('mousemove', (event) => event.buttons || move(event))
  box.addEventListener('mouseleave', (event) => event.buttons || send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: -1, y: -1 }))
  box.addEventListener('contextmenu', (event) => event.preventDefault())
  box.addEventListener('wheel', (event) => {
    event.preventDefault()
    const by = event.deltaMode ? LINE : 1
    rolled = { event, x: (rolled?.x ?? 0) + event.deltaX * by, y: (rolled?.y ?? 0) + event.deltaY * by }
    soon()
  }, { passive: false })

  // The keyboard

  const type = (text) => text && send('Input.insertText', { text })

  /** The Tab key. After the last element, the page lets the keyboard go. */
  async function tab(back) {
    const key = { key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9, modifiers: back ? 8 : 0 }
    send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...key })
    send('Input.dispatchKeyEvent', { type: 'keyUp', ...key })
    if (!(await value('document.hasFocus()'))) left(back)
  }

  /** The browser has a clipboard of its own, which the person never sees. */
  async function copy() {
    const text = await value('getSelection().toString()')
    if (text) await navigator.clipboard.writeText(text)
  }

  function press(event) {
    // It is on its way to be a letter.
    if (event.isComposing || event.keyCode === 229) return
    // The keys of the app are not for a page.
    event.stopPropagation()
    const { type: kind, key, shiftKey } = event
    const isCommand = isMac ? event.metaKey : event.ctrlKey
    const letter = isCommand && !event.altKey ? key.toLowerCase() : ''
    // The text comes with "paste".
    if (letter === 'v') return
    event.preventDefault()
    if (keeps(event)) return
    if (isTab(event) && !isCommand) return void (kind === 'keydown' && tab(shiftKey).catch(() => {}))
    if (kind === 'keydown' && (letter === 'c' || letter === 'x')) copy().catch(() => {})
    send('Input.dispatchKeyEvent', keyFrom(event, isMac))
  }
  for (const name of ['keydown', 'keyup']) field.addEventListener(name, press)
  field.addEventListener('focus', ({ relatedTarget: from }) => {
    // It also comes here after a press, or when a menu closes.
    if (tabs && from) tab(Boolean(field.compareDocumentPosition(from) & Node.DOCUMENT_POSITION_FOLLOWING)).catch(() => {})
  })
  field.addEventListener('paste', (event) => {
    event.preventDefault()
    type(event.clipboardData.getData('text/plain'))
  })
  const compose = (text) => send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length })
  field.addEventListener('compositionupdate', ({ data }) => compose(data))
  // Chromium tells the finished letter here. WebKitGTK may tell it in an ordinary "input" after this.
  field.addEventListener('compositionend', ({ data }) => {
    if (data) type(data)
    else compose('')
    field.value = ''
  })
  field.addEventListener('input', ({ data, inputType, isComposing }) => {
    if (isComposing || /Composition/.test(inputType)) return
    type(data)
    field.value = ''
  })

  return {
    box,
    field,
    focus,
    begin,
    /** Where the person pressed last. */
    pressed: () => pressed,
    /** What the mouse is over. */
    shape({ cursor, hint }) {
      box.style.cursor = cursor
      box.title = hint
    },
  }
}
