// Dragging a tab and all that are chosen with it, or a chat from the list. It follows the mouse itself, because the drag and drop
// of the browser does not say where the mouse is outside of the window.
import { computed, reactive, watch } from 'vue'
import { on } from '../engine.js'
import { passOn, windowAt } from '../host.js'
import { attempt } from '../store.js'
import { allWith, BAR, bring, canSplit, enterTab, homeOf, layout, lead, moveAll, shown, tabOf } from './layout.js'
import { leave, picture } from './leaving.js'
import { give, listen, tearOff } from './travel.js'
import { leaves } from './tree.js'

export const drag = reactive({
  /** What the mouse holds, as in `open`, or null. It can come from another window. */
  at: null,
  /** How many go together. */
  count: 1,
  /** The tabs that are dragged, if they stand in this window. */
  tabs: [],
  x: 0,
  y: 0,
  /** Where they would go: { pane, side } or { pane, before }. `row` is the row of tabs under the mouse; anything else has the box to show. */
  target: null,
  /** The mouse is outside. Letting go opens a window, unless it is `over` another one. */
  out: false,
  over: false,
  /** Whether it is over another one shows only when it is let go. */
  late: false,
  /** For a moment at the start, the window is pictured as it is. Nothing of the drag may be seen yet. */
  taken: true,
})

/** Where they would go, as far as the person may see it. */
export const aim = computed(() => (drag.taken ? drag.target : null))

/** When the tab in use came to the front. That is often the press that begins a drag. */
let came = 0
watch(() => layout.active, () => (came = performance.now()), { flush: 'sync' })

/** The mouse must move this far, or a click with an unsteady hand would be a drag. */
const START = 6
/** Someone who misses the row of tabs by a little does not want a new window. */
const EDGE = 40
/** After this time without a word, whoever drags something over this window from another one is gone. In milliseconds. */
const QUIET = 2000
/** So near to an end of a row, the row moves on, so many pixels in every frame. */
const [NEAR, STEP] = [24, 8]

const inside = (value, from, to) => Math.min(Math.max(value, from), to)

/** The place in this window for something that is let go at x, y. `moving` are the ids of the tabs, if they are from here. */
function targetAt(x, y, moving = []) {
  const area = document.getElementById('panes').getBoundingClientRect()
  const [px, py] = [x - area.x, y - area.y]
  const found = shown.value.leaves.find(({ box }) => px >= box.x && py >= box.y && px < box.x + box.w && py < box.y + box.h)
  if (!found) return null
  const { leaf: { id: pane, tabs }, box } = found
  if (py < box.y + BAR) {
    const at = (id) => document.getElementById(`tab-${id}`).getBoundingClientRect()
    // Only a place that can be seen.
    const { left, right } = rowOf(pane).getBoundingClientRect()
    const mouse = inside(x, left, right - 1)
    const before = tabs.find((id) => mouse < at(id).x + at(id).width / 2) ?? ''
    return { row: pane, pane: homeOf(before || tabs.at(-1))?.id ?? pane, before }
  }
  const inner = { x: box.x, y: box.y + BAR, w: box.w, h: box.h - BAR }
  const [right, down] = [(px - inner.x) / inner.w, (py - inner.y) / inner.h]
  const [near, side] = [[right, 'left'], [1 - right, 'right'], [down, 'top'], [1 - down, 'bottom']].sort((a, b) => a[0] - b[0])[0]
  if (near < 0.3 && canSplit(pane, side, moving)) {
    const half = { ...inner }
    if (side === 'left' || side === 'right') half.w /= 2
    else half.h /= 2
    if (side === 'right') half.x += half.w
    if (side === 'bottom') half.y += half.h
    return { pane, side, box: half }
  }
  return tabs.includes(moving[0]) ? null : { pane, box: inner }
}
/** The element of a row of tabs, in TabBar.vue. */
const rowOf = (pane) => document.getElementById(`row-${pane}`)

function reset() {
  Object.assign(drag, { at: null, count: 1, tabs: [], target: null, out: false, over: false, late: false, taken: true })
}

/** The click that follows when the button comes up belongs to the drag. */
function noClick() {
  const stop = (click) => click.stopPropagation()
  addEventListener('click', stop, { capture: true, once: true })
  setTimeout(() => removeEventListener('click', stop, { capture: true }))
}

let next
/** A row that goes on moves along while something is held at one of its ends. */
function roll() {
  if (!drag.at) return
  next = requestAnimationFrame(roll)
  const row = drag.target?.row && rowOf(drag.target.row)
  if (!row) return
  const { left, right } = row.getBoundingClientRect()
  const before = row.scrollLeft
  if (drag.x < left + NEAR) row.scrollLeft -= STEP
  else if (drag.x > right - NEAR) row.scrollLeft += STEP
  if (row.scrollLeft !== before) drag.target = targetAt(drag.x, drag.y, drag.tabs)
}
watch(() => Boolean(drag.at), (now) => (cancelAnimationFrame(next), now && roll()))

/** Call it when the mouse goes down on something that can be dragged. With a `tab`, all that are chosen with it come along. */
export function startDrag(event, at, tab = '') {
  if (event.button !== 0 || !event.isPrimary) return
  const handle = event.currentTarget
  const from = { x: event.clientX, y: event.clientY }
  /** What all of them show, and the number of the one that the mouse holds. */
  let all = [at]
  let held = 0
  /** The other window under the mouse, and whether we are asking for it. */
  let other = ''
  let asking = false
  let beat
  /** The window that they are going to be. It hangs at the mouse outside of this one, see leaving.js. */
  let small = null

  const tellOther = (label, spot) => {
    clearInterval(beat)
    if (other && other !== label) passOn(other, { over: null }).catch(() => {})
    other = label
    if (!label) return
    const tell = () => passOn(label, { over: { at, count: all.length, ...spot } }).catch(() => {})
    tell()
    // It would forget a mouse that rests.
    beat = setInterval(tell, QUIET / 2)
  }

  async function lookOutside(x, y) {
    if (asking) return
    asking = true
    const { window: under, late = false } = await windowAt(x, y).catch(() => ({}))
    asking = false
    if (!drag.at || !drag.out) return
    Object.assign(drag, { over: Boolean(under), late })
    tellOther(under?.label ?? '', { x: under?.x, y: under?.y })
    small?.away(Boolean(under))
  }

  function move(event) {
    const { clientX: x, clientY: y } = event
    if (!drag.at) {
      if (Math.hypot(x - from.x, y - from.y) < START) return
      const tabs = tab ? allWith(tab) : []
      if (tab) {
        lead(tab)
        all = tabs.map((id) => tabOf(id).at)
        held = tabs.indexOf(tab)
      }
      Object.assign(drag, { at, count: all.length, tabs })
      if (picture.works) {
        small = leave(all, held, tab, came)
        drag.taken = false
        small.taken.then(() => (drag.taken = true))
      }
      handle.setPointerCapture(event.pointerId)
    }
    const here = x >= 0 && y >= 0 && x < innerWidth && y < innerHeight
    const out = x < -EDGE || y < -EDGE || x >= innerWidth + EDGE || y >= innerHeight + EDGE
    Object.assign(drag, { x, y, out, target: here ? targetAt(x, y, drag.tabs) : null })
    if (out) {
      small?.show()
      small?.away(Boolean(other))
      return lookOutside(event.screenX, event.screenY)
    }
    small?.away(true)
    // Around this window, letting go does nothing. So the other one shows no place either.
    drag.over = false
    tellOther('')
  }

  async function drop(event) {
    end()
    if (!drag.at) return
    const { target, out } = drag
    noClick()
    reset()
    if (target || !out) small?.end()
    if (target) return tabOf(tab) ? moveAll(tab, target) : bring(at, target)
    follow()
    if (out) {
      await attempt(async () => {
        const mouse = await windowAt(event.screenX, event.screenY)
        if (mouse.window) await give(mouse.window.label, all, { x: mouse.window.x, y: mouse.window.y }, held)
        else await tearOff(all, mouse, held, small)
      })
      small?.end()
    }
    // Not before that, or it would forget the place that it shows.
    tellOther('')
  }

  /** The mouse chose the pane of this tab, and the click that brings the keyboard along does not come after a drag. */
  const follow = () => tab && enterTab()

  function end() {
    clearInterval(beat)
    removeEventListener('pointermove', move)
    removeEventListener('pointerup', drop)
    removeEventListener('pointercancel', cancel)
    removeEventListener('keydown', key, true)
  }

  function cancel() {
    end()
    tellOther('')
    small?.end()
    if (drag.at) follow()
    reset()
  }

  function key(event) {
    if (event.key !== 'Escape' || !drag.at) return
    event.stopPropagation()
    cancel()
    addEventListener('pointerup', noClick, { once: true })
  }

  addEventListener('pointermove', move)
  addEventListener('pointerup', drop)
  addEventListener('pointercancel', cancel)
  addEventListener('keydown', key, true)
}

// The other side: something is dragged over this window from another one. Its places are in physical pixels.
let quiet
const own = (value) => value / devicePixelRatio
listen((x, y) => {
  // The place that the person saw. Its row may have moved along, and moves back as soon as nothing is held any more. Its pane may just
  // have gone.
  const isThere = leaves(layout.root).some(({ id }) => id === drag.target?.pane)
  const spot = isThere ? drag.target : targetAt(own(x), own(y))
  clearTimeout(quiet)
  reset()
  return spot
})
on('window', ({ message: { over } }) => {
  if (over === undefined) return
  clearTimeout(quiet)
  if (!over) return reset()
  const [x, y] = [own(over.x), own(over.y)]
  Object.assign(drag, { at: over.at, count: over.count, tabs: [], x, y, out: false, target: targetAt(x, y) })
  // The other window may be gone before it can say that it is over.
  quiet = setTimeout(reset, QUIET)
})
