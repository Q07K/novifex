// Where the keyboard goes. There is one rule: whoever shows a tab calls `enter`. When the thing that has the keyboard goes
// away, for whatever reason, the tab in use gets it without anyone asking.
// A tab that still loads gets the keyboard when it is ready. Until then a hidden field holds it, so that no letter is lost.
import { nextTick } from 'vue'

/** The hidden field, in Layout.vue. */
export const HOLDER = 'keyboard-holder'
const holder = () => document.getElementById(HOLDER)

/** Nothing that a person sees has the keyboard. */
export const isFree = () => [document.body, holder()].includes(document.activeElement)

/** Where the keyboard was in each tab, or null if it is to go to the message box. */
const places = new Map()
export const rememberPlace = (id, element) => places.set(id, element)

/** Tabs that still load: { id, text }, with what was typed for them. The last one is to get the keyboard. */
let waiting = []
let isComposing = false
/** No key was pressed since the mouse was used, or since the start. */
let isPointing = true
/** What got the keyboard without a ring. */
let hushed = null

/** What was typed so far belongs to this tab. An Enter was meant for a box that was not there yet, so it sends nothing. */
function take(tab) {
  tab.text += holder().value.replace(/\n+$/, '')
  holder().value = ''
}

export function forgetPlace(id) {
  places.delete(id)
  if (waiting.at(-1)?.id === id) take(waiting.at(-1))
  waiting = waiting.filter((tab) => tab.id !== id)
}

/** What the tab shows, once something can be done there. A pane that still reads says so with `aria-busy`. */
function readyView(id) {
  const view = document.getElementById(id ? `view-${id}` : 'start')
  const pane = view?.firstElementChild
  return pane && pane.ariaBusy !== 'true' && !view.closest('[inert]') ? view : null
}

/** What a pane marks with `data-keyboard`, or the text box in it. The notes to what is quoted stand before that one. */
function markedIn(view) {
  const marked = view.querySelector('[data-keyboard]')
  return marked?.querySelector('textarea:not(.note)') ?? marked
}

/** From the first key on, the ring shows where the keys go. */
function pressed() {
  isPointing = false
  if (hushed && hushed === document.activeElement) {
    // The browser decides about the ring only when something gets the keyboard.
    hushed.blur()
    hushed.focus({ preventScroll: true, focusVisible: true })
  }
  hushed = null
}

/** After a text box, the browser would draw the focus ring even if nobody pressed a key. */
function focusIn(view, id) {
  for (const place of [places.get(id), markedIn(view), view]) {
    if (place) hushed = isPointing && !place.matches('textarea, input, [contenteditable]') ? place : null
    place?.focus({ preventScroll: true, ...(hushed && { focusVisible: false }) })
    if (view.contains(document.activeElement)) return
  }
}

function typeIn(box, text) {
  if (!text || !box?.matches('textarea, input')) return
  box.setRangeText(text, box.selectionStart, box.selectionEnd, 'end')
  box.dispatchEvent(new Event('input', { bubbles: true }))
}

function arrive() {
  // Moving the keyboard would break a Korean letter that is being put together.
  if (isComposing) return
  for (const tab of waiting) {
    const view = readyView(tab.id)
    if (!view) continue
    if (tab === waiting.at(-1)) {
      take(tab)
      // If the person clicked somewhere else in the meantime, the keyboard stays there.
      if (document.activeElement === holder()) focusIn(view, tab.id)
    }
    waiting = waiting.filter((other) => other !== tab)
    typeIn(markedIn(view), tab.text)
  }
  if (!waiting.length) watcher.disconnect()
}
const watcher = new MutationObserver(arrive)

/** Puts the keyboard into a tab, or into the start page if `id` is empty: where it was, or where the pane wants it. */
export async function enter(id) {
  await nextTick()
  const before = waiting.at(-1)
  // While the window starts, nobody knows yet which tab it will be.
  if (before && !before.id) waiting = []
  else if (before && before.id !== id) take(before)
  const view = readyView(id)
  if (view) return void ((view.contains(document.activeElement) && places.get(id) !== null) || focusIn(view, id))
  const tab = waiting.find((one) => one.id === id) ?? { id, text: '' }
  waiting = [...waiting.filter((one) => one !== tab), tab]
  holder().focus({ preventScroll: true })
  watcher.observe(document.body, { subtree: true, childList: true, attributeFilter: ['aria-busy', 'inert'] })
}

const canHold = (element) => element.isConnected && element.checkVisibility({ visibilityProperty: true }) && !element.matches(':disabled') && !element.closest('[inert]')

/** Starts to look after the keyboard. `inUse()` gives the id of the tab in use. */
export function watchKeyboard(inUse) {
  let last = null
  async function look() {
    await nextTick()
    if (!last || document.activeElement !== document.body) return
    // Otherwise the person clicked on nothing, or a field gave it up on purpose.
    if (!canHold(last)) {
      const dialog = document.querySelector('dialog:modal')
      if (dialog) dialog.focus()
      else enter(inUse())
    }
    last = null
  }
  document.addEventListener('pointerdown', () => ((isPointing = true), (hushed = null)), true)
  document.addEventListener('keydown', pressed, true)
  document.addEventListener('focusin', ({ target }) => (last = target))
  document.addEventListener('focusout', ({ relatedTarget }) => relatedTarget || look())
  // While another program is in front, the browser tells nothing.
  addEventListener('focus', look)
  document.addEventListener('compositionstart', ({ target }) => (isComposing = target === holder()))
  // The next letter can begin with the same key.
  document.addEventListener('compositionend', () => setTimeout(() => ((isComposing = false), arrive())))
}
