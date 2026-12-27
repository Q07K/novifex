// The page of a browser pane is a window of its own that lies over ours. This tells it where to be, and when to make room
// because something of ours has to be seen in its place: a menu, a dialog, a message, or something that is dragged.

/** No thing of ours that opens over a pane is smaller than this. */
const STEP = { x: 64, y: 32 }
/** Lines between panes may reach a little into them. */
const EDGE = 8
const QUIET = 100

const meets = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

function isCovered(element, box) {
  const above = [...document.querySelectorAll(':popover-open, dialog[open]')].filter((other) => !other.contains(element))
  if (above.some((other) => meets(box, other.getBoundingClientRect()) || other.matches(':modal'))) return true
  for (let y = box.top + EDGE; y < box.bottom - EDGE; y += STEP.y) {
    for (let x = box.left + EDGE; x < box.right - EDGE; x += STEP.x) {
      const hit = document.elementFromPoint(x, y)
      if (hit && !element.contains(hit)) return true
    }
  }
  return false
}

/**
 * Calls `see({ box, covered })` when the place of `element` changes. `box` is null while it cannot be seen at all.
 * Returns a function that ends this.
 */
export function follow(element, see) {
  let last = ''
  let next = 0
  let looked = 0
  let covered = false
  let dragging = false
  let timer

  function look() {
    next = 0
    const box = element.getBoundingClientRect()
    const shows = box.width >= 1 && box.height >= 1 && element.checkVisibility({ visibilityProperty: true })
    // The place has to be right in every frame. Looking for things above it takes longer.
    const wait = QUIET - (performance.now() - looked)
    if (wait <= 0) {
      looked = performance.now()
      covered = shows && (dragging || isCovered(element, box))
    } else {
      clearTimeout(timer)
      timer = setTimeout(soon, wait)
    }
    const { left, top, width, height } = box
    const now = shows ? { box: { left, top, width, height }, covered } : { box: null, covered: false }
    if (JSON.stringify([now, devicePixelRatio]) === last) return
    last = JSON.stringify([now, devicePixelRatio])
    see(now)
  }
  const soon = () => (next ||= requestAnimationFrame(look))
  const atOnce = () => {
    looked = 0
    soon()
  }
  const drag = ({ type }) => {
    dragging = type === 'dragstart'
    atOnce()
  }

  const sizes = new ResizeObserver(soon)
  sizes.observe(element)
  const changes = new MutationObserver(soon)
  changes.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'style', 'hidden', 'inert'] })
  const dialogs = new MutationObserver(atOnce)
  dialogs.observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] })
  const ears = [[atOnce, 'toggle'], [soon, 'resize', 'scroll', 'transitionend', 'animationend'], [drag, 'dragstart', 'dragend', 'drop']]
  for (const [ear, ...names] of ears) for (const name of names) addEventListener(name, ear, true)
  soon()

  return () => {
    cancelAnimationFrame(next)
    clearTimeout(timer)
    for (const watcher of [sizes, changes, dialogs]) watcher.disconnect()
    for (const [ear, ...names] of ears) for (const name of names) removeEventListener(name, ear, true)
  }
}
