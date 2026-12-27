import { onMounted, onUnmounted } from 'vue'

/**
 * `hear` gets the keys that are pressed in `root`, and also those in what is around it: when something in a pane goes away
 * that had the keyboard, the pane gets it. What another one has used up does not come here, nor what is for an open menu.
 */
export function hearKeys(root, hear) {
  const key = (event) => {
    if (event.defaultPrevented || event.target.closest('[popover], dialog')) return
    if (root.value.contains(event.target) || event.target.contains(root.value)) hear(event)
  }
  onMounted(() => document.addEventListener('keydown', key))
  onUnmounted(() => document.removeEventListener('keydown', key))
}
