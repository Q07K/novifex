// One menu for the whole window, opened with the right mouse button or a button. ContextMenu.vue draws it.
import { shallowReactive } from 'vue'

/** `of` says whose menu is open, for the button that opened it. */
export const menu = shallowReactive({ label: '', x: 0, y: 0, items: [], count: 0, of: '' })

/** `event` is a click, a "contextmenu" event or the key for it. `items` are those of ui/Menu.vue. */
export function openMenu(event, label, items, of = '') {
  event.preventDefault()
  event.stopPropagation()
  // The window itself has no box.
  const mouse = (event.type === 'contextmenu' && event.button === 2) || event.currentTarget === window
  const { x, bottom: y } = mouse ? { x: event.clientX, bottom: event.clientY } : event.currentTarget.getBoundingClientRect()
  const show = () => Object.assign(menu, { label, items, of, x, y, count: menu.count + 1 })
  // Windows tells it after the button came up. The others tell it before, and that would close a menu that is open already.
  if (event.buttons) addEventListener('pointerup', () => setTimeout(show), { capture: true, once: true })
  else show()
}
