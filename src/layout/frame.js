// The window has no title bar of its own. The first row of the page is one, see src-tauri/src/frame.rs.
import { reactive } from 'vue'
import { on } from '../engine.js'
import { inApp, windowDo, windowFrame } from '../host.js'
import { BAR } from './layout.js'
import { titleBar } from './title-bar.js'

/** The buttons under the mouse and held down, from left to right, or null. */
export const frame = reactive({ over: null, down: null, maximized: false })
export const hasFrame = inApp

/** Whether this place moves the window: it is in the first row, and there is no button and no tab. */
function isBar({ target, clientX: x, clientY: y }) {
  if (y >= BAR) return false
  // Behind a question nothing can be used, but the window can still be moved.
  if (target.tagName === 'DIALOG') {
    const { left, right, top, bottom } = target.getBoundingClientRect()
    return x < left || x > right || y < top || y > bottom
  }
  // Before the start, the page does not hear the mouse, and what lies around it does.
  return target.matches('.app') || Boolean(target.closest('[data-bar]') && !target.closest('button, [role=tab], .corner'))
}

if (hasFrame) {
  let scale = 0
  const measure = () => {
    if (scale === devicePixelRatio) return
    scale = devicePixelRatio
    windowFrame(scale).then((look) => Object.assign(frame, look), () => {})
  }
  measure()
  addEventListener('resize', measure)
  on('frame', (look) => Object.assign(frame, look))
  const { down, move, up } = titleBar(windowDo, navigator.userAgent.includes('Linux'))
  addEventListener('mousemove', move, true)
  addEventListener('mouseup', up, true)
  addEventListener('mousedown', (event) => {
    if (event.button !== 0 || !isBar(event)) return
    event.preventDefault()
    event.stopPropagation()
    // From here on Windows has the mouse, so the page would not see that the click is over, and a menu would stay open.
    document.querySelectorAll(':popover-open:not([popover=manual])').forEach((menu) => menu.hidePopover())
    down(event)
  }, true)
  addEventListener('contextmenu', (event) => {
    if (!isBar(event)) return
    event.preventDefault()
    windowDo('menu')
  }, true)
}
