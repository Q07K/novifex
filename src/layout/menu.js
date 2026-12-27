// One menu for the whole window, opened with the right mouse button or a button. ContextMenu.vue draws it.
import { shallowReactive } from 'vue'

/** `of` says whose menu is open, for the button that opened it. */
export const menu = shallowReactive({ label: '', x: 0, y: 0, items: [], count: 0, of: '' })

/** `event` is a click, a "contextmenu" event or the key for it. `items` are those of ui/Menu.vue. */
export function openMenu(event, label, items, of = '') {
  event.preventDefault()
  event.stopPropagation()
  const box = event.currentTarget.getBoundingClientRect()
  const mouse = event.type === 'contextmenu' && event.button === 2
  Object.assign(menu, { label, items, of, x: mouse ? event.clientX : box.x, y: mouse ? event.clientY : box.bottom, count: menu.count + 1 })
}
