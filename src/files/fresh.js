// Keeps the screen like the files. Any program can change them without a word, so we look again and again.
import { inject, onUnmounted, watch } from 'vue'
import { on } from '../engine.js'

const PAUSE = 2000

/**
 * Runs `look` now and every two seconds while the tab can be seen and the window is in front. When something has happened,
 * it runs at once and gets `true`. Never twice at a time. Returns a function for looking at once.
 */
export function keepFresh(look) {
  const tab = inject('tab')
  let timer
  let running = false
  let wanted = false
  let ended = false

  async function run(all) {
    clearTimeout(timer)
    if (ended) return
    if (running) return void (wanted = true)
    running = true
    await look(all)
    running = false
    if (!wanted) return void (ended || (timer = setTimeout(tick, PAUSE)))
    wanted = false
    await run(true)
  }
  const tick = () => (tab.shown && document.hasFocus() ? run(false) : (timer = setTimeout(tick, PAUSE)))
  const back = () => tab.shown && run(true)

  const stop = on('changed', back)
  addEventListener('focus', back)
  watch(() => tab.shown, back)
  onUnmounted(() => {
    ended = true
    clearTimeout(timer)
    stop()
    removeEventListener('focus', back)
  })
  run(true)
  return () => run(true)
}
