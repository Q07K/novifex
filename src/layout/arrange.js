// Dragging a project to another place in the list. Chats and tabs go another way, see drag.js, because they can leave the list and the window.
import { gapAt } from '../projects/order.js'
import { noClick, START } from './drag.js'

/** So near to an end of the list, it moves along, so many pixels in every frame. */
const [NEAR, STEP] = [24, 8]

/**
 * Call it when the mouse goes down on the project of `folder`. `list` is the element that scrolls, each of its `rows()` is `high` pixels
 * high, and `show` gets { place } while the project is dragged and null after it. `place` and what `drop` gets are as in `gapAt`.
 * It gives a function that ends the drag without a change.
 */
export function startMove(event, { list, high, rows, folder, show, drop }) {
  if (event.button !== 0 || !event.isPrimary) return () => {}
  const from = { x: event.clientX, y: event.clientY }
  let mouse = null
  let place = null
  let next

  function look() {
    const { left, right, top } = list.getBoundingClientRect()
    place = mouse.x < left || mouse.x >= right ? null : gapAt(rows(), folder, (mouse.y - top + list.scrollTop) / high)
    show({ place })
  }

  /** What stands in the list can change under a mouse that rests, too. */
  function roll() {
    next = requestAnimationFrame(roll)
    const { top, bottom } = list.getBoundingClientRect()
    if (mouse.y < top + NEAR) list.scrollTop -= STEP
    else if (mouse.y > bottom - NEAR) list.scrollTop += STEP
    look()
  }

  function move(event) {
    const { clientX: x, clientY: y } = event
    if (!mouse) {
      if (Math.hypot(x - from.x, y - from.y) < START) return
      // Not the row, because it goes away when the list moves on.
      list.setPointerCapture(event.pointerId)
      next = requestAnimationFrame(roll)
    }
    mouse = { x, y }
    look()
  }

  function end() {
    cancelAnimationFrame(next)
    removeEventListener('pointermove', move)
    removeEventListener('pointerup', up)
    removeEventListener('pointercancel', end)
    removeEventListener('keydown', key, true)
    if (mouse) show(null)
  }

  function up() {
    end()
    if (!mouse) return
    noClick()
    if (place) drop(place)
  }

  function key(event) {
    if (event.key !== 'Escape' || !mouse) return
    event.stopPropagation()
    end()
    addEventListener('pointerup', noClick, { once: true })
  }

  addEventListener('pointermove', move)
  addEventListener('pointerup', up)
  addEventListener('pointercancel', end)
  addEventListener('keydown', key, true)
  return end
}
