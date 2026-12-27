// Where the shown tab of each pane stands. Its colour spreads from there along the bar below, see `.spread` in style.css.
import { shallowReactive } from 'vue'

/** By the id of the tab: { x, w }, its middle from the left edge of the pane and its width, in pixels. */
export const standing = shallowReactive({})

export function stand(id, x, w) {
  const now = standing[id]
  if (now?.x !== x || now.w !== w) standing[id] = { x, w }
}
