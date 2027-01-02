// Where the shown tab of each pane stands. In the pane in use its colour spreads from there along the bar below, see spread.css.
import { shallowReactive } from 'vue'
import { milliseconds } from '../chat/flight.js'

/** By the id of the tab: { x, w }, its middle from the left edge of the page below and its width, in pixels. */
export const standing = shallowReactive({})

export function stand(id, x, w) {
  const now = standing[id]
  if (now?.x !== x || now.w !== w) standing[id] = { x, w }
}

let running
/**
 * Another tab is in use: the colour of the tab before runs back up. `tint` is that colour if its page is hidden now, because then it runs
 * up in the bar of the new one. How the new colour comes in is in spread.css.
 */
export function drain(from, to, tint) {
  running?.cancel()
  const bar = document.getElementById(`view-${tint ? to : from}`)?.querySelector('.spread')
  if (!bar || !standing[from] || matchMedia('(prefers-reduced-motion: reduce)').matches) return
  if (tint) {
    const { x, w } = standing[from]
    for (const [name, value] of Object.entries({ '--old-x': `${x}px`, '--old-w': `${w}px`, '--old-tint': tint })) bar.style.setProperty(name, value)
  }
  const css = getComputedStyle(document.documentElement)
  running = bar.animate([{ opacity: 1, scale: '1 1' }, { opacity: 1, scale: '0.8 0' }], {
    pseudoElement: tint ? '::after' : '::before',
    duration: 0.8 * milliseconds(css.getPropertyValue('--duration-normal')),
    easing: css.getPropertyValue('--ease-out'),
  })
}
