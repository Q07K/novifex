// The pointer of the model, so that the person sees what it is about to use. It is for the person alone: the mouse stays
// theirs, and a page neither sees the pointer nor hears of its way.
import { h, render } from 'vue'
import { MousePointer2 } from '../ui/icons.js'

/** A long way or a small goal takes longer, like with a hand. It rests before it presses, so that the person sees what is meant. */
const LEAST = 100
const MOST = 300
const REST = 100
const FRAME = 16
/** The icon has its usual size, and its tip is not in the corner. While it presses, it is a little smaller. */
const SIZE = 24
const TIP = 4
const HELD = 0.85
const pause = (ms) => new Promise((done) => setTimeout(done, ms))

/**
 * The way to something that is `size` wide: { ms, at }, where `at(part)` is the place after that part of the time. It bends a
 * little, starts and ends softly, and is fastest before the middle. Nothing about it is left to chance.
 */
export function wayTo(from, to, size = SIZE) {
  const [dx, dy] = [to.x - from.x, to.y - from.y]
  const far = Math.hypot(dx, dy)
  if (far < 1) return { ms: 0, at: () => to }
  const ms = Math.min(MOST, Math.max(LEAST, 33 + 53 * Math.log2(far / Math.max(size, 8) + 1)))
  const bend = (Math.min(far * 0.15, 60) / far) * (dx * dy < 0 ? -1 : 1)
  const over = { x: (from.x + to.x) / 2 - dy * bend, y: (from.y + to.y) / 2 + dx * bend }
  const at = (part) => {
    const time = Math.min(1, part) ** 0.8
    const s = time ** 3 * (10 - 15 * time + 6 * time ** 2)
    const on = (side) => (1 - s) ** 2 * from[side] + 2 * s * (1 - s) * over[side] + s ** 2 * to[side]
    return { x: on('x'), y: on('y') }
  }
  return { ms, at }
}

/** A canvas with the icon in the colours of the app. */
function paint(scale, held) {
  const box = document.createElement('div')
  box.style.cssText = 'display: none; color: var(--color-accent); background: var(--color-on-accent)'
  document.body.append(box)
  render(h(MousePointer2), box)
  const { color, backgroundColor } = getComputedStyle(box)
  const shape = new Path2D(box.querySelector('path').getAttribute('d'))
  render(null, box)
  box.remove()

  const side = Math.ceil(SIZE * scale)
  const pen = Object.assign(document.createElement('canvas'), { width: side, height: side }).getContext('2d')
  pen.scale(scale, scale)
  if (held) {
    pen.translate(TIP, TIP)
    pen.scale(HELD, HELD)
    pen.translate(-TIP, -TIP)
  }
  pen.lineJoin = 'round'
  // The edge in the other colour keeps it visible on every page.
  for (const [width, paint] of [[4, backgroundColor], [1.333, color]]) {
    pen.lineWidth = width
    pen.strokeStyle = paint
    pen.stroke(shape)
  }
  pen.fillStyle = color
  pen.fill(shape)
  return pen.canvas
}

/** The same as `Picture` in src-tauri/src/browser.rs wants it. */
function draw(scale, held) {
  const canvas = paint(scale, held)
  const side = canvas.width
  const { data } = canvas.getContext('2d').getImageData(0, 0, side, side)
  const pixels = []
  for (let n = 0; n < data.length; n += 4) {
    const solid = data[n + 3]
    for (const part of [2, 1, 0]) pixels.push(Math.round((data[n + part] * solid) / 255))
    pixels.push(solid)
  }
  return { width: side, height: side, pixels }
}

/**
 * `move({ x, y, picture })` puts it there and `move(null)` takes it away. Where nobody watches (`watched()` is false), or who
 * does wants less motion, it is there at once. Places are pixels of the page, and `scale` says how many of the screen each has.
 */
export function pointerOf(move, watched, picture = draw) {
  let place = null
  let shown = ''
  let turn = 0

  async function put(to, scale, held = false) {
    place = { x: to.x, y: to.y, scale }
    const own = globalThis.devicePixelRatio ?? 1
    const look = `${own} ${held} ${globalThis.document?.documentElement.dataset.theme} ${globalThis.matchMedia?.('(prefers-color-scheme: dark)').matches}`
    const what = { x: Math.round(to.x * scale - TIP * own), y: Math.round(to.y * scale - TIP * own), picture: look === shown ? null : picture(own, held) }
    shown = look
    // The work goes on without it.
    await move(what).catch((error) => {
      shown = ''
      console.warn('The pointer of the model does not show:', error)
    })
  }

  return {
    /** Whether it took time, so that the page can be another one now. `middle()` is where it comes from the first time. */
    async glide(to, scale, middle) {
      const mine = ++turn
      if (!watched() || globalThis.document?.hidden || globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
        await put(to, scale)
        return false
      }
      const way = wayTo(place ?? (await middle()), to, to.size)
      for (const start = performance.now(); mine === turn; ) {
        const now = performance.now()
        const part = way.ms ? (now - start) / way.ms : 1
        await put(way.at(part), scale)
        if (part >= 1) break
        await pause(FRAME - (performance.now() - now))
      }
      await pause(REST)
      return true
    },
    async press(at, scale) {
      const mine = ++turn
      await put(at, scale, true)
      // Nobody waits for it.
      pause(REST).then(() => mine === turn && place && put(place, scale))
    },
    hide() {
      turn++
      if (place) move(null).catch(() => {})
      place = null
    },
  }
}

/**
 * The same pointer where the app itself draws the page into `box`, as on macOS and Linux. There it is a part of the app's own
 * screen, above the picture of the page. So the page cannot know of it either, and the mouse goes through it.
 */
export function pointerIn(box, watched, picture = paint) {
  let shown = null
  return pointerOf(async (point) => {
    if (!point) return shown?.remove()
    if (point.picture) {
      shown?.remove()
      shown = point.picture
    }
    const own = globalThis.devicePixelRatio ?? 1
    const size = `${shown.width / own}px`
    Object.assign(shown.style, { position: 'absolute', left: 0, top: 0, width: size, height: size, pointerEvents: 'none', transform: `translate(${point.x / own}px, ${point.y / own}px)` })
    if (shown.parentNode !== box) box.append(shown)
  }, watched, picture)
}
