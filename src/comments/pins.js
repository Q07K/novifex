/**
 * Numbered pins of comments on the elements of a page. It runs inside of pages (../design/inside.js, ../browser/page.js),
 * so it uses no names from outside. `shadow` is where they are drawn, `find` is `stay` of ../design/again.js, and `boxOf`
 * gives the place of an element in the page as {x, y, width, height}.
 */
export function pinner(shadow, find, boxOf) {
  const SOONEST = 500
  const LATEST = 8000
  const SIZE = 28
  /** So far a place may be out of sight and still have its pin. */
  const NEAR = 8
  const pins = new Map()
  /** An element of a frame that has gone still says that it is connected. */
  const isThere = (element) => Boolean(element?.isConnected && element.ownerDocument.defaultView)

  /** A page that wrote the element anew has another one in its place. Looking for it takes long, so ever more rarely. */
  function seek(pin) {
    if (!pin.old || isThere(pin.element) || Date.now() < pin.next) return
    pin.next = Date.now() + pin.wait
    pin.wait = Math.min(pin.wait * 2, LATEST)
    pin.element = find(pin.old) ?? pin.element
  }

  /** From now on, a comment is on this element. */
  const hold = (id, element) => pins.set(id, { ...pins.get(id), element })

  /** `list` holds {id, label, old, at}: `old` is what `find` needs, and `at` is a place in the box, from 0 to 1. */
  function set(list) {
    for (const [id, pin] of pins) {
      if (list.some((one) => one.id === id)) continue
      pin.mark?.remove()
      pins.delete(id)
    }
    for (const { id, label, old, at } of list) {
      const pin = { ...pins.get(id), old, at, next: 0, wait: SOONEST }
      if (!pin.mark) {
        pin.mark = document.createElementNS('http://www.w3.org/1999/xhtml', 'div')
        // Its lower left corner points at the place. The same look as on the canvas, see ../canvas/Comments.vue.
        pin.mark.style.cssText = `position: fixed; display: none; box-sizing: border-box; min-width: ${SIZE}px; height: ${SIZE}px; padding: 0 5px; border: 2px solid #ffffff; border-radius: 14px 14px 14px 0; background: #1f56b5; color: #ffffff; font: 600 12px/24px system-ui, sans-serif; text-align: center; box-shadow: 0 2px 8px rgb(0 0 0 / 30%); transform-origin: 0 100%; pointer-events: none`
        shadow.append(pin.mark)
      }
      pin.mark.textContent = label
      pins.set(id, pin)
    }
  }

  /** Again for every frame, because the page may scroll and change. A page that is shown small needs a larger `size`. */
  function draw(size = 1) {
    for (const pin of pins.values()) {
      if (!pin.mark) continue
      seek(pin)
      const box = isThere(pin.element) && boxOf(pin.element)
      const x = box && box.x + box.width * pin.at.x
      const y = box && box.y + box.height * pin.at.y
      const shows = box && box.width + box.height > 0 && x > -NEAR && x < innerWidth + NEAR && y > -NEAR && y < innerHeight + NEAR
      pin.mark.style.display = shows ? 'block' : 'none'
      // At an edge, it still shows as a whole.
      if (shows) Object.assign(pin.mark.style, { left: `${Math.max(0, Math.min(x, innerWidth - SIZE * size))}px`, top: `${Math.max(SIZE * size, y) - SIZE}px`, transform: `scale(${size})` })
    }
  }

  /** The comment whose pin is at this place of the screen, or ''. */
  function under(x, y) {
    const isIn = ({ mark }) => {
      const r = mark?.getBoundingClientRect()
      return r && x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }
    return [...pins].findLast(([, pin]) => isIn(pin))?.[0] ?? ''
  }

  /** The element of a comment, or undefined. */
  function elementOf(id) {
    const pin = pins.get(id)
    if (pin) seek(pin)
    return isThere(pin?.element) ? pin.element : undefined
  }
  /** A comment as {id, at, box, gone}. `gone` says that its element is not in the page any more. */
  function about(id) {
    const element = elementOf(id)
    return pins.has(id) ? { id, at: pins.get(id).at, box: element ? boxOf(element) : { x: 0, y: 0, width: 0, height: 0 }, gone: !element } : null
  }
  return { hold, set, draw, under, elementOf, about }
}
