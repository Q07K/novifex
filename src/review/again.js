import { inject, onUnmounted, watch } from 'vue'

/** Files also change outside of the app, and nobody tells it. So `load` runs when the person comes back to the window or the tab. */
export function whenBack(load) {
  const tab = inject('tab')
  const back = () => tab.shown && load()
  watch(() => tab.shown, back)
  window.addEventListener('focus', back)
  onUnmounted(() => window.removeEventListener('focus', back))
}
