// Marks the tab of a form while `is()` says that it holds something that would be lost. Closing the tab or the window
// asks first then.
import { inject, onUnmounted, watch } from 'vue'

export function unsavedWhile(is) {
  const { unsaved } = inject('tab')
  const form = Symbol()
  watch(is, (now) => (now ? unsaved.add(form) : unsaved.delete(form)), { immediate: true })
  onUnmounted(() => unsaved.delete(form))
}

/** The same while something runs in the tab that stops when it closes. The question has other words then. */
export function runsWhile(is) {
  const tab = inject('tab')
  watch(is, (now) => (tab.runs = Boolean(now)), { immediate: true })
  onUnmounted(() => (tab.runs = false))
}
