// When the card with the whole name of a tab shows, and where. TabCard.vue draws it.
import { reactive } from 'vue'
import { faceOf } from './face.js'
import { tabOf } from './layout.js'

/** The tab that it is about, and the place below that one. */
export const card = reactive({ id: '', x: 0, y: 0 })

/** The first card waits, so that nothing flickers under a mouse that passes by. The next ones come at once. */
const WAIT = 300
/** Between two tabs there is a gap, in which the card must not go away. */
const GAP = 100
let timer
/** When the last card went because the mouse left. Whoever comes back soon does not wait again. */
let left = -WAIT
/** The last thing that the person used was the keyboard, to go somewhere. */
let byKey = false

export function hush() {
  clearTimeout(timer)
  card.id = ''
  left = -WAIT
}

/** Whether a part of the name cannot be seen, or not all of it. */
function isCut(part) {
  // The widths in whole pixels hide a title that is cut by less than one.
  const range = document.createRange()
  range.selectNodeContents(part)
  return !part.offsetWidth || range.getBoundingClientRect().width > part.getBoundingClientRect().width + 0.1
}

/** Shows the card, if it says more than the tab. */
function tell(id) {
  clearTimeout(timer)
  const tab = tabOf(id)
  const element = document.getElementById(`tab-${id}`)
  // Next to an open menu, it would be in the way.
  if (!tab || !element || document.querySelector(':popover-open:not([popover=manual])')) return hush()
  const parts = [...element.querySelectorAll('.title > span')].filter((part) => part.textContent)
  const [box, row] = [element, element.parentElement].map((one) => one.getBoundingClientRect())
  const { news, whose } = faceOf(tab)
  if (box.right <= row.left || box.left >= row.right || !(news || whose || parts.some(isCut))) return hush()
  Object.assign(card, { id, x: Math.max(box.left, row.left), y: box.bottom })
}

/** The mouse comes to a tab. */
export function over(event, id) {
  if (event.pointerType === 'touch' || event.buttons) return
  clearTimeout(timer)
  if (card.id || performance.now() - left < WAIT) tell(id)
  else timer = setTimeout(tell, WAIT, id)
}

/** The mouse leaves a tab. */
export function away() {
  clearTimeout(timer)
  if (!card.id) return
  timer = setTimeout(() => {
    hush()
    left = performance.now()
  }, GAP)
}

/** The keyboard comes to a tab. A menu that gives it back is not quite gone at that moment, and no popover can open then. */
export function focused(id) {
  clearTimeout(timer)
  if (byKey) timer = setTimeout(tell, 0, id)
}

/** The tab of the card may have moved. */
export const again = () => card.id && tell(card.id)

addEventListener('pointerdown', () => ((byKey = false), hush()), true)
addEventListener('keydown', ({ key }) => {
  byKey = key !== 'Escape'
  if (!byKey) hush()
}, true)
addEventListener('blur', hush)
