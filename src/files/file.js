// The file that a tab shows, as it is now.
import { ref, shallowRef, watch } from 'vue'
import { ask } from '../engine.js'
import { contentOf, stampOf } from './content.js'
import { keepFresh } from './fresh.js'

/** Before that, a word about loading would only flicker. */
const SLOW = 300

/**
 * `at()` is {folder, path}. Gives { content, gone, problem, slow, again }: `content` as files.rs has it, which stays the same
 * object while the file does, and `gone` if there is no such file any more. `enter(path)` is called if it is a folder.
 */
export function useFile(at, enter) {
  const content = shallowRef(null)
  const gone = ref(false)
  const problem = ref('')
  const slow = ref(false)

  /** They wait for a look that begins after they asked. */
  let waiting = []
  async function look() {
    const mine = waiting
    waiting = []
    await read()
    mine.forEach((done) => done())
  }
  async function read() {
    const { folder, path } = at()
    const isIt = () => at().path === path
    const isNew = content.value?.path !== path
    if (isNew) gone.value = false
    if (!path) return void ((content.value = null), (problem.value = ''), (slow.value = false))
    const timer = isNew && setTimeout(() => (slow.value = isIt()), SLOW)
    try {
      const [now] = await ask('files', 'known', { folder, paths: [path] })
      if (!isIt()) return
      if (now.folder) {
        slow.value = false
        return enter(now.path)
      }
      if (now.path && (isNew || stampOf(now) !== stampOf(content.value))) {
        const next = await contentOf(folder, now.path, stampOf(now))
        if (!isIt()) return
        content.value = next
        // It may have been written in another way, for example with \.
        at().path = next.path
      }
      if (!now.path && isNew) content.value = null
      gone.value = !now.path
      problem.value = ''
    } catch (error) {
      if (!isIt()) return
      if (isNew) content.value = null
      problem.value = error.message
    } finally {
      clearTimeout(timer)
      // The word about loading may be about another file by now.
      if (isIt()) slow.value = false
    }
  }
  // Nobody waits for a file that is not wanted any more.
  let leave = () => {}
  const run = keepFresh(() => Promise.race([look(), new Promise((done) => (leave = done))]))
  watch(() => at().path, () => leave())
  /** Resolves once a look that began after this is over. */
  const again = () => new Promise((done) => (waiting.push(done), run()))
  return { content, gone, problem, slow, again }
}
